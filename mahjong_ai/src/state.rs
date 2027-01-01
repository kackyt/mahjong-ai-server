use crate::strategy::mj0::mj0_seeded;
use mahjong_core::mahjong_generated::open_mahjong::{GameStateT, PaiT};

pub struct AIStateWrapper<'a> {
    pub game_state: &'a GameStateT,
    pub(crate) discarded: [bool; 34],
    pub visible_counts: [u8; 34],
    pub remain_counts: [u8; 34],
    pub my_tehai_counts: [u8; 34],
    pub kikenhai: [f64; 34],
    pub nokorihai: [f64; 34],
}

impl<'a> AIStateWrapper<'a> {
    pub fn new(game_state: &'a GameStateT) -> Self {
        Self::seeded(game_state, rand::random(), &Default::default())
    }

    pub(crate) fn seeded(game_state: &'a GameStateT, seed: u64, history: &[Vec<PaiT>; 4]) -> Self {
        let (nokorihai, kikenhai, _, _, _) = mj0_seeded(game_state, seed, history);

        let mut visible_counts = [0; 34];
        let mut my_tehai_counts = [0; 34];

        // 1. Count tiles in my hand (tehai)
        let myself = &game_state.players[game_state.teban as usize];
        for pai in &myself.tehai[..myself.tehai_len as usize] {
            if pai.pai_num < 34 {
                visible_counts[pai.pai_num as usize] += 1;
                my_tehai_counts[pai.pai_num as usize] += 1;
            }
        }

        if myself.tsumohai.pai_num < 34 {
            visible_counts[myself.tsumohai.pai_num as usize] += 1;
            my_tehai_counts[myself.tsumohai.pai_num as usize] += 1;
        }

        // 2. Count discards (kawahai)
        let mut discarded = [false; 34];
        for (i, player) in game_state.players.iter().enumerate() {
            for pai in history[i]
                .iter()
                .chain(&player.kawahai[..player.kawahai_len as usize])
            {
                if i == game_state.teban as usize && pai.pai_num < 34 {
                    discarded[pai.pai_num as usize] = true;
                }
                if pai.pai_num < 34 && !pai.is_nakare {
                    visible_counts[pai.pai_num as usize] += 1;
                }
            }
        }

        // 3. Melds
        for player in &game_state.players {
            for mentsu in &player.mentsu[..player.mentsu_len as usize] {
                for p in &mentsu.pai_list[..mentsu.pai_len as usize] {
                    if p.pai_num < 34 {
                        visible_counts[p.pai_num as usize] += 1;
                    }
                }
            }
        }

        // 4. Doras
        for dora in game_state.get_dora() {
            if dora.pai_num < 34 {
                visible_counts[dora.pai_num as usize] += 1;
            }
        }

        let mut remain_counts = [0; 34];
        for i in 0..34 {
            // MJ0 returns estimated remaining count in `nokorihai`.
            // Should we use MJ0's estimate or exact visibility?
            // `remain_counts` in score logic is usually (4 - visible).
            // But MJ0 estimation provides "Tiles not held by opponents and not in dead wall".
            // Actually MJ0 `nokorihai` is `average(wall_counts)`.
            // So it includes tiles in the wall.
            // My score logic (shuntsu_point etc) iterates:
            // "probability *= (avail_in_wall) / rest"
            // So we need "Expected number of tile i in wall".
            // `nokorihai[i]` IS exactly that!

            // So we can use `nokorihai` (rounded or as f64).
            // My previous code used `remain_counts` (u8) and cast to f64.
            // I should update `remain_counts` to use MJ0 if possible, or provide f64 accessor.
            // But `AIStateWrapper` struct has `remain_counts: [u8; 34]`.
            // I will keep `remain_counts` as (4 - visible) for strict checks,
            // but add `nokorihai` array for probability calc.

            if visible_counts[i] > 4 {
                remain_counts[i] = 0;
            } else {
                remain_counts[i] = 4 - visible_counts[i];
            }
        }

        Self {
            game_state,
            discarded,
            visible_counts,
            remain_counts,
            my_tehai_counts,
            kikenhai,
            nokorihai,
        }
    }

    pub fn get_remain_count(&self, pai: usize) -> u8 {
        if pai < 34 {
            self.remain_counts[pai]
        } else {
            0
        }
    }
}
