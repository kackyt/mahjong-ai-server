use crate::fast_eval::{evaluate_candidates, EvalConfig};
use crate::state::AIStateWrapper;
use anyhow::Result;
use itertools::Itertools;
use mahjong_core::mahjong_generated::open_mahjong::{GameStateT, PaiT};

/// 捨て牌の評価
/// 14枚一括完成形探索により各候補牌の期待値を決定的に計算し、最も高い期待値の牌を選択
pub fn eval_sutehai(game_state: &GameStateT) -> Result<(usize, f64)> {
    eval_sutehai_seeded(game_state, rand::random())
}

/// 試行の乱数を固定して候補牌を評価する。
pub fn eval_sutehai_seeded(game_state: &GameStateT, seed: u64) -> Result<(usize, f64)> {
    eval_sutehai_with_history(game_state, seed, &Default::default())
}

/// 固定長の河から退避された捨て牌を含めて評価する。
pub fn eval_sutehai_with_history(
    game_state: &GameStateT,
    seed: u64,
    history: &[Vec<PaiT>; 4],
) -> Result<(usize, f64)> {
    let wrapper = AIStateWrapper::seeded(game_state, seed, history);
    let myself = &game_state.players[game_state.teban as usize];

    // 候補牌の収集（重複除外）
    let mut candidates: Vec<usize> = myself
        .tehai
        .iter()
        .take(myself.tehai_len as usize)
        .map(|p| p.pai_num as usize)
        .filter(|&p| p < 34)
        .collect();

    if myself.tsumohai.pai_num < 34 {
        candidates.push(myself.tsumohai.pai_num as usize);
    }

    let unique_candidates: Vec<usize> = candidates.into_iter().unique().collect();
    let config = EvalConfig::default();
    let results = evaluate_candidates(&wrapper, &unique_candidates, &config);

    results
        .into_iter()
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .ok_or_else(|| anyhow::anyhow!("No results"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mahjong_core::mahjong_generated::open_mahjong::{PaiT, PlayerT};

    #[test]
    #[ignore]
    fn test_eval_sutehai_basic() {
        let mut game_state = GameStateT {
            players: [
                PlayerT::default(),
                PlayerT::default(),
                PlayerT::default(),
                PlayerT::default(),
            ],
            teban: 0,
            ..Default::default()
        };

        let player = &mut game_state.players[0];
        let tiles = vec![0, 1, 2, 3, 4, 5, 9, 10, 11, 18, 19, 20, 27];
        for (i, t) in tiles.iter().enumerate() {
            player.tehai[i] = PaiT {
                pai_num: *t as u8,
                id: 0,
                is_tsumogiri: false,
                is_riichi: false,
                is_nakare: false,
            };
        }
        player.tehai_len = tiles.len() as u32;

        player.tsumohai = PaiT {
            pai_num: 28,
            id: 0,
            is_tsumogiri: false,
            is_riichi: false,
            is_nakare: false,
        };

        // We need to set up minimal valid game state for MJ0
        // (dora_len, players, etc).
        game_state.dora_len = 1;
        // Default taku has zeros.

        let result = eval_sutehai(&game_state);
        assert!(result.is_ok());
        let (pai, score) = result.unwrap();
        println!("Best discard: {}, Score: {}", pai, score);

        assert!(pai == 27 || pai == 28);
    }
}
