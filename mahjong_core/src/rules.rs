//! 対局ルールの判定と精算。数値設定の意味は docs/rules.md を参照。
use crate::{
    agari::Agari,
    mahjong_generated::open_mahjong::{
        GameStateT, MentsuFlag, MentsuT, MentsuType, PaiT, PlayerT, RuleT,
    },
    shanten::{all_of_chiitoitsu, all_of_kokushi, all_of_mentsu, PaiState},
};

impl RuleT {
    pub fn is_red(&self, num: u8, id: u8) -> bool {
        matches!(num, 4 | 13 | 22)
            && ((self.aka_type != 0 && id == 0) || (self.aka_type == 2 && num == 13 && id == 1))
    }

    pub fn is_glass(&self, tile: &PaiT) -> bool {
        self.enable_glass_pai && tile.id < 3
    }
}

pub(crate) fn waits(hand: &[PaiT], melds: &[MentsuT]) -> Vec<u8> {
    if hand.len() + melds.len() * 3 != 13 {
        return vec![];
    }
    // 槓は面子数では一組だが、待ち牌の残数には四枚すべてを含める。
    let mut owned = [0u8; 34];
    for tile in hand {
        owned[tile.pai_num as usize] += 1;
    }
    for meld in melds {
        for tile in &meld.pai_list[..meld.pai_len as usize] {
            owned[tile.pai_num as usize] += 1;
        }
    }
    (0..34)
        .filter(|&num| {
            if owned[num as usize] >= 4 {
                return false;
            }
            let mut state = PaiState::from(hand);
            let tile = PaiT {
                pai_num: num,
                ..Default::default()
            };
            state.append(&tile);
            !all_of_mentsu(&mut state, melds.len()).is_empty()
                || (melds.is_empty()
                    && (!all_of_chiitoitsu(&state).is_empty()
                        || !all_of_kokushi(&state).is_empty()))
        })
        .collect()
}

impl PlayerT {
    pub(crate) fn hand(&self) -> &[PaiT] {
        &self.tehai[..self.tehai_len as usize]
    }
    pub(crate) fn calls(&self) -> &[MentsuT] {
        &self.mentsu[..self.mentsu_len as usize]
    }
    /// 手牌(ツモ牌を含む)と副露数から求めたシャンテン数。和了形なら -1。
    pub fn shanten(&self) -> i32 {
        // tehai の tehai_len 以降には副露で詰める前の牌が残るため、有効な範囲だけを数える
        let mut state = PaiState::from(self.hand());
        if self.is_tsumo {
            state.append(&self.tsumohai);
        }
        state.get_shanten(self.mentsu_len as usize)
    }
    pub(crate) fn furiten(&self, waits: &[u8]) -> bool {
        self.kawahai[..self.kawahai_len as usize]
            .iter()
            .any(|p| waits.contains(&p.pai_num))
    }

    /// 固定長の河から退避した捨て牌によるフリテンを判定する。
    pub fn furiten_with_extra(&self, extra: &[PaiT]) -> bool {
        if extra.is_empty() {
            return false;
        }
        let w = waits(self.hand(), self.calls());
        extra.iter().any(|tile| w.contains(&tile.pai_num))
    }

    pub(crate) fn kuikae(&self, n: u8) -> bool {
        if self.is_tsumo {
            return false;
        }
        let Some(m) = self.calls().last() else {
            return false;
        };
        let Some(i) = m.pai_list[..m.pai_len as usize]
            .iter()
            .position(|p| p.flag != MentsuFlag::FLAG_NONE)
        else {
            return false;
        };
        let called = m.pai_list[i].pai_num;
        n == called
            || (m.mentsu_type == MentsuType::TYPE_SHUNTSU
                && n / 9 == called / 9
                && ((i == 0 && n == called + 3) || (i == 2 && n + 3 == called)))
    }
}

impl GameStateT {
    pub(crate) fn can_ankan(&self, who: usize, kan: &MentsuT) -> bool {
        let n = kan.pai_list[0].pai_num;
        let p = &self.players[who];
        if !p.is_riichi {
            return true;
        }
        if self.rule.kan_in_riichi == 0 || !p.is_tsumo || p.tsumohai.pai_num != n {
            return false;
        }
        let rest: Vec<_> = p
            .hand()
            .iter()
            .filter(|t| t.pai_num != n)
            .cloned()
            .collect();
        let before = waits(p.hand(), p.calls());
        let mut after = p.calls().to_vec();
        after.push(kan.clone());
        !before.is_empty() && before == waits(&rest, &after)
    }

    pub(crate) fn reveal_kan_dora(&mut self) {
        self.dora_len = (self.dora_len + 1).min(5);
        if self.rule.uradora_type >= 2 {
            self.uradora_len = self.dora_len;
        }
    }

    /// 形式聴牌なしの場合は、少なくとも一つの待ちでロン役が必要。
    pub fn tenpai_players(&self) -> Vec<usize> {
        (0..self.player_len as usize)
            .filter(|&i| {
                let p = &self.players[i];
                let w = waits(p.hand(), p.calls());
                if self.rule.enable_keiten {
                    return !w.is_empty();
                }
                w.into_iter().any(|n| {
                    let tile = PaiT {
                        pai_num: n,
                        ..Default::default()
                    };
                    self.ron_value(i, &tile).is_some()
                })
            })
            .collect()
    }

    /// 各局の割れ目を対局IDと局番号から再現する。
    pub fn wareme(&self) -> Option<usize> {
        if !self.rule.enable_wareme || self.player_len != 4 {
            return None;
        }
        let index = (self.bakaze * 4 + self.oya + self.tsumobou) as usize % 16;
        Some(self.game_id[index] as usize % 4)
    }

    // 包の成立に必要な最後の三元牌・風牌を鳴かせた席と、その役満分。
    fn pao(&self, winner: usize, agari: &Agari) -> Option<(usize, i32)> {
        if !self.rule.enable_pao || self.player_len != 4 {
            return None;
        }
        let mut dragons = 0;
        let mut winds = 0;
        for m in self.players[winner].calls() {
            let n = m.pai_list[0].pai_num;
            let name = match n {
                31..=33 => {
                    dragons += 1;
                    if dragons != 3 {
                        continue;
                    }
                    "大三元"
                }
                27..=30 => {
                    winds += 1;
                    if winds != 4 {
                        continue;
                    }
                    "大四喜"
                }
                _ => continue,
            };
            let (_, han) = agari.yaku.iter().find(|(y, _)| y == name)?;
            let offset = m.pai_list[..m.pai_len as usize]
                .iter()
                .find_map(|p| match p.flag {
                    MentsuFlag::FLAG_KAMICHA => Some(3),
                    MentsuFlag::FLAG_TOIMEN => Some(2),
                    MentsuFlag::FLAG_SIMOCHA => Some(1),
                    _ => None,
                })?;
            let unit = if winner == self.oya as usize {
                48000
            } else {
                32000
            };
            return Some(((winner + offset) % 4, -han * unit));
        }
        None
    }

    /// 本場・供託は倍にしない。和了者の受取額は各家の支払額の合計。
    pub(crate) fn settle(
        &mut self,
        winner: usize,
        loser: Option<usize>,
        agari: &Agari,
    ) -> [Option<i32>; 4] {
        let mut payments = [0; 4];
        let mut honba = [0; 4];
        let count = self.player_len as usize;
        let pao = self.pao(winner, agari);
        let normal = agari.score - pao.map_or(0, |(_, amount)| amount);
        if let Some(l) = loser {
            payments[l] = normal;
            honba[l] = self.tsumobou as i32 * 300;
            if let Some((liable, amount)) = pao {
                payments[l] += amount / 2;
                payments[liable] += amount / 2;
            }
        } else {
            for i in 0..count {
                if i == winner {
                    continue;
                }
                let divisor = if winner == self.oya as usize {
                    3
                } else if i == self.oya as usize {
                    2
                } else {
                    4
                };
                payments[i] = (normal + divisor * 100 - 1) / (divisor * 100) * 100;
                honba[i] = self.tsumobou as i32 * 100;
            }
            if let Some((liable, amount)) = pao {
                payments[liable] += amount;
                if normal == 0 {
                    honba = [0; 4];
                    honba[liable] = self.tsumobou as i32 * 300;
                }
            }
        }
        let mut diff = [0; 4];
        let wareme = self.wareme();
        for i in 0..count {
            let multiplier = if wareme == Some(i) || wareme == Some(winner) {
                2
            } else {
                1
            };
            let transfer = payments[i] * multiplier + honba[i];
            diff[i] -= transfer;
            diff[winner] += transfer;
        }
        if count == 1 {
            diff[winner] = agari.score + self.tsumobou as i32 * 300;
        }
        diff[winner] += self.riichibou as i32 * 1000;
        self.riichibou = 0;
        for (p, d) in self.players.iter_mut().zip(diff) {
            p.score += d;
        }
        diff.map(Some)
    }
}

#[cfg(test)]
#[path = "rules_test.rs"]
mod tests;
