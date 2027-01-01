use anyhow::{Context, Result};
use mahjong_ai::evaluator::eval_sutehai_with_history;
use mahjong_core::{
    mahjong_generated::open_mahjong::{GameStateT, PaiT},
    shanten::PaiState,
};
use serde::Serialize;
#[derive(Clone, Copy, Debug, clap::ValueEnum, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Ai {
    Type4,
    Baseline,
}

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

pub fn choose(s: &GameStateT, ai: Ai, seed: u64, history: &[Vec<PaiT>; 4]) -> Result<usize> {
    let p = &s.players[s.teban as usize];
    let len = p.tehai_len as usize;
    if p.is_riichi {
        return Ok(len);
    }
    match ai {
        Ai::Baseline => Ok(baseline(s).0),
        Ai::Type4 => {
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
    }
}
