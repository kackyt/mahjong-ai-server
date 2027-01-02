use anyhow::{Context, Result};
use mahjong_ai::evaluator::eval_sutehai_with_history;
use mahjong_core::{
    mahjong_generated::open_mahjong::{GameStateT, PaiT},
    shanten::PaiState,
};
use serde::Serialize;

/// 席ごとに指定できる打牌AI。
#[derive(Clone, Copy, Debug, clap::ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Ai {
    /// 期待値を探索する既存のAI
    Type4,
    /// 打牌後のシャンテン数だけで選ぶ比較用のAI
    Baseline,
    /// 動作確認用。四人打ち専用の状態付きプレイヤー
    Mock,
}

impl AsRef<str> for Ai {
    fn as_ref(&self) -> &str {
        match self {
            Self::Type4 => "type4",
            Self::Baseline => "baseline",
            Self::Mock => "mock",
        }
    }
}

impl Ai {
    /// 組み込みAIの従来のJSONでは、却下がなければ診断欄を省略する。
    pub fn register(self, builder: crate::SimulatorBuilder) -> crate::SimulatorBuilder {
        builder.register(
            self.as_ref().to_owned(),
            Box::new(move || Ok(self.create())),
            matches!(self, Self::Mock),
            self.supports_solo(),
        )
    }

    fn supports_solo(self) -> bool {
        !matches!(self, Self::Mock)
    }

    pub fn validate(self, solo: bool) -> Result<()> {
        anyhow::ensure!(!solo || self.supports_solo(), "mock は四人打ち専用です");
        Ok(())
    }

    pub fn create(self) -> Box<dyn crate::player::Player> {
        use crate::player::{Common, Mock};
        match self {
            Self::Mock => Box::<Mock>::default(),
            Self::Type4 => Box::new(Common(type4)),
            Self::Baseline => Box::new(Common(|s, _, _| Ok(baseline(s).0))),
        }
    }
}

/// 打牌後のシャンテン数が最小になる牌の位置と、そのシャンテン数を返す。同点は先頭を選ぶ。
/// 位置が手牌の枚数と等しい場合はツモ切りを表す。
pub fn baseline(s: &GameStateT) -> (usize, i32) {
    let p = &s.players[s.teban as usize];
    let mut tiles = p.tehai[..p.tehai_len as usize].to_vec();
    if p.is_tsumo {
        tiles.push(p.tsumohai.clone());
    }
    (0..tiles.len())
        .map(|i| {
            let mut hand = tiles.clone();
            hand.remove(i);
            (i, PaiState::from(&hand).get_shanten(p.mentsu_len as usize))
        })
        .min_by_key(|&(_, n)| n)
        .expect("打牌できる手牌")
}

fn type4(s: &GameStateT, seed: u64, history: &[Vec<PaiT>; 4]) -> Result<usize> {
    let p = &s.players[s.teban as usize];
    let len = p.tehai_len as usize;
    // 既存AIはツモ牌の有無を牌番号で判定する。鳴き直後だけ無効牌にする。
    let mut after_call;
    let input = if p.is_tsumo {
        s
    } else {
        after_call = s.clone();
        after_call.players[s.teban as usize].tsumohai.pai_num = 255;
        &after_call
    };
    let (tile, _) = eval_sutehai_with_history(input, seed, history)?;
    if p.is_tsumo && p.tsumohai.pai_num as usize == tile {
        return Ok(len);
    }
    p.tehai[..len]
        .iter()
        .position(|t| t.pai_num as usize == tile)
        .context("AIが手牌にない牌を選択しました")
}
