//! 和了の結果を、役名の付いた一覧にまとめる。
//!
//! 役・符・点数の規則は [`crate::fast_agari`] が持つ。ここでは面子分解の形をそろえて
//! 渡し、結果を表示や記録に使う [`Agari`] へ直すだけにする。

use anyhow::Context;

use crate::fast_agari::{
    eval_chiitoi, eval_kokushi, eval_standard, AgariContext, CompactMentsu, HandValue,
};
use crate::mahjong_generated::open_mahjong::{
    GameStateT, Mentsu, MentsuFlag, MentsuPai, MentsuType, Pai,
};
use crate::yaku::Yaku;

#[derive(Default, Debug, Clone)]
pub struct Agari {
    pub score: i32,
    pub fu: i32,
    pub han: i32,
    pub yaku: Vec<(String, i32)>, // 役名, 飜数
}

const KAZE_STR: [char; 4] = ['東', '南', '西', '北'];

impl Agari {
    fn new(ctx: &AgariContext, value: &HandValue) -> Self {
        let mut yaku: Vec<_> = value
            .yaku
            .iter()
            .map(|y| {
                let name = match y {
                    Yaku::Bakaze => format!("{} {}", y.name(), KAZE_STR[ctx.bakaze as usize]),
                    Yaku::Jikaze => format!("{} {}", y.name(), KAZE_STR[ctx.zikaze as usize]),
                    _ => y.name().to_string(),
                };
                (name, y.han(ctx.menzen))
            })
            .collect();
        let bonuses = [
            ("赤ドラ", value.red),
            ("ドラ", value.dora),
            ("裏ドラ", value.uradora),
        ];
        yaku.extend(
            bonuses
                .into_iter()
                .filter(|&(_, n)| n > 0)
                .map(|(name, n)| (name.to_string(), n)),
        );
        Self {
            score: ctx.calc_score_from_han_fu(value.han(), value.fu, value.yakumans),
            fu: value.fu,
            han: if value.yakumans > 0 {
                value.yakumans * 13
            } else {
                value.han()
            },
            yaku,
        }
    }
}

pub trait AgariBehavior {
    /// 分解の候補 `mentsu` のうち、最も高い和了を求める。役がなければ 0 点の結果を返す。
    ///
    /// 和了牌には [`add_machi_to_mentsu`] で印を付けておく。点数は子の額で、親の倍率は含まない。
    fn get_best_agari(
        &self,
        who: usize,
        mentsu: &[Vec<Mentsu>],
        fulo: &[Mentsu],
        nukidora: usize,
        is_ron: bool,
    ) -> anyhow::Result<Agari>;
}

pub fn add_machi_to_mentsu(mentsu: &[Vec<Mentsu>], p: &Pai) -> Vec<Vec<Mentsu>> {
    let mut result = Vec::new();

    // 各mentsu_vecに対して処理を行う
    for mentsu_vec in mentsu.iter() {
        let mut positions = Vec::new();

        // ツモフラグを立てるべき牌の位置を探す
        for (index, mentsu_subvec) in mentsu_vec.iter().enumerate() {
            for (index2, mentsu_sub) in mentsu_subvec
                .pai_list()
                .iter()
                .take(mentsu_subvec.pai_len() as usize)
                .enumerate()
            {
                if mentsu_sub.pai_num() == p.pai_num() {
                    positions.push((index, index2));
                    break;
                }
            }
        }

        if !positions.is_empty() {
            // ツモのすべての組み合わせを生成
            for &pos in &positions {
                let temp_vecs = mentsu_vec
                    .iter()
                    .enumerate()
                    .map(|(idx, mentsu)| {
                        if idx == pos.0 {
                            let mut mentsu_t = mentsu.unpack();
                            let pai = &mut mentsu_t.pai_list[pos.1];
                            pai.flag = MentsuFlag::FLAG_AGARI;
                            pai.id = p.id();

                            mentsu_t.pack()
                        } else {
                            *mentsu
                        }
                    })
                    .collect::<Vec<Mentsu>>();
                result.push(temp_vecs);
            }
        }
    }

    result
}

/// ドラ表示牌の牌番号から、ドラになる牌番号を求める。
pub fn dora_pai_num(pai_num: u8) -> u8 {
    // 北
    if pai_num == 30 {
        return 27;
    }

    // 中
    if pai_num == 33 {
        return 31;
    }

    if pai_num % 9 == 8 {
        return pai_num - 8;
    }

    pai_num + 1
}

impl AgariBehavior for GameStateT {
    fn get_best_agari(
        &self,
        who: usize,
        mentsu: &[Vec<Mentsu>],
        fulo: &[Mentsu],
        nukidora: usize,
        is_ron: bool,
    ) -> anyhow::Result<Agari> {
        let mut ctx = AgariContext::with_melds_actual(self, who, fulo.iter().copied());
        ctx.dora_open += nukidora as i32;
        // 面子分解で手牌の個体IDは失われるため、赤ドラは実牌から数える。
        let hand_red = self.players[who]
            .hand()
            .iter()
            .filter(|p| self.rule.is_red(p.pai_num, p.id))
            .count() as i32;

        mentsu
            .iter()
            .map(|m| {
                let win = m
                    .iter()
                    .enumerate()
                    .find_map(|(i, m)| Some((i, agari_pai(m)?)));
                let win_red = win.is_some_and(|(_, p)| self.rule.is_red(p.pai_num(), p.id()));
                ctx.red_count = ctx.red_open + hand_red + i32::from(win_red);
                eval_mentsu(&ctx, m, win.map(|(i, p)| (i, p.pai_num())), !is_ron)
                    .map_or_else(Agari::default, |value| Agari::new(&ctx, &value))
            })
            .max_by_key(|x| x.score)
            .context("Agari tehai or yaku not found")
    }
}

/// 組に含まれる和了牌。
fn agari_pai(mentsu: &Mentsu) -> Option<&MentsuPai> {
    mentsu
        .pai_list()
        .iter()
        .take(mentsu.pai_len() as usize)
        .find(|p| p.flag() == MentsuFlag::FLAG_AGARI)
}

/// 1つの分解を、形に合った判定へ渡す。`win` は和了牌を含む組の番号と牌番号。
fn eval_mentsu(
    ctx: &AgariContext,
    mentsu: &[Mentsu],
    win: Option<(usize, u8)>,
    is_tsumo: bool,
) -> Option<HandValue> {
    let first = |m: &Mentsu| m.pai_list().get(0).pai_num();
    let is_pair = |m: &Mentsu| m.mentsu_type() == MentsuType::TYPE_ATAMA;
    match mentsu.len() {
        13 => eval_kokushi(ctx, win.is_some_and(|(i, _)| is_pair(&mentsu[i]))),
        7 if mentsu.iter().all(is_pair) => {
            eval_chiitoi(ctx, &std::array::from_fn(|i| first(&mentsu[i])), is_tsumo)
        }
        _ => {
            let compact: Vec<_> = mentsu
                .iter()
                .map(|m| match m.mentsu_type() {
                    MentsuType::TYPE_ATAMA => CompactMentsu::atama(first(m)),
                    MentsuType::TYPE_SHUNTSU => CompactMentsu::shuntsu(first(m)),
                    _ => CompactMentsu::koutsu(first(m)),
                })
                .collect();
            // 和了牌の印がなければ、どの組も待ちとして扱わない。
            let (idx, pai) = win.unwrap_or((usize::MAX, 0));
            eval_standard(ctx, &compact, idx, pai, is_tsumo)
        }
    }
}

#[cfg(test)]
mod rule_tests {
    use super::*;
    use crate::mahjong_generated::open_mahjong::{MentsuPai, RuleT};

    fn group(kind: MentsuType, n: u8) -> Mentsu {
        let mut tiles = [MentsuPai::new(n, 0, MentsuFlag::FLAG_NONE); 4];
        if kind == MentsuType::TYPE_SHUNTSU {
            tiles[1].set_pai_num(n + 1);
            tiles[2].set_pai_num(n + 2);
        }
        let len = if kind == MentsuType::TYPE_ATAMA { 2 } else { 3 };
        Mentsu::new(&tiles, len, kind)
    }

    /// 役なしなら `None`。
    fn agari(
        game: &GameStateT,
        who: usize,
        hand: &[Mentsu],
        fulo: &[Mentsu],
        is_ron: bool,
    ) -> Option<Agari> {
        let agari = game
            .get_best_agari(who, &[hand.to_vec()], fulo, 0, is_ron)
            .unwrap();
        (agari.score > 0).then_some(agari)
    }

    fn has_yaku(agari: &Agari, name: &str, han: i32) -> bool {
        agari.yaku.contains(&(name.to_string(), han))
    }

    #[test]
    fn pinfu_tsumo_and_rule_roundtrip() {
        let mut game = GameStateT {
            rule: RuleT::standard(),
            ..Default::default()
        };
        let hand = [0, 11, 19, 14].map(|n| group(MentsuType::TYPE_SHUNTSU, n));
        let mut hand = hand.to_vec();
        hand.push(group(MentsuType::TYPE_ATAMA, 6));
        assert_eq!(agari(&game, 0, &hand, &[], false).unwrap().fu, 20);
        game.rule.disable_pinfu_tsumo = true;
        game.rule = game.rule.pack().unpack();
        let tsumo = agari(&game, 0, &hand, &[], false).unwrap();
        assert!(!has_yaku(&tsumo, "平和", 1));
        assert_eq!(tsumo.fu, 30);
        let ron = agari(&game, 0, &hand, &[], true).unwrap();
        assert!(has_yaku(&ron, "平和", 1));
    }

    #[test]
    fn open_hand_rules() {
        let mut game = GameStateT {
            rule: RuleT::standard(),
            ..Default::default()
        };
        let hand = [
            group(MentsuType::TYPE_ATAMA, 6),
            group(MentsuType::TYPE_SHUNTSU, 11),
            group(MentsuType::TYPE_SHUNTSU, 19),
            group(MentsuType::TYPE_SHUNTSU, 14),
        ];
        let pon = group(MentsuType::TYPE_KOUTSU, 2);
        let white = group(MentsuType::TYPE_KOUTSU, 31);
        let open = agari(&game, 0, &hand, &[pon], true).unwrap();
        assert!(has_yaku(&open, "断么九", 1));
        game.rule.enable_kuitan = false;
        assert!(agari(&game, 0, &hand, &[pon], true).is_none());
        let hand = &hand[..3];
        let open = agari(&game, 0, hand, &[pon, white], true).unwrap();
        assert!(has_yaku(&open, "役牌 白", 1));
        game.rule.enable_atozuke = false;
        assert!(agari(&game, 0, hand, &[pon, white], true).is_none());
        let open = agari(&game, 0, hand, &[white, pon], true).unwrap();
        assert!(has_yaku(&open, "役牌 白", 1));
    }

    #[test]
    fn east_pair_does_not_make_a_middle_sequence_count_for_chanta() {
        let game = GameStateT {
            rule: RuleT::standard(),
            ..Default::default()
        };
        // 東の雀頭を二重に数えると、345索があっても混全帯么九になる。
        let hand = [
            group(MentsuType::TYPE_ATAMA, 27),
            group(MentsuType::TYPE_KOUTSU, 0),
            group(MentsuType::TYPE_SHUNTSU, 9),
            group(MentsuType::TYPE_SHUNTSU, 20),
        ];
        let chi = group(MentsuType::TYPE_SHUNTSU, 15);
        let agari = agari(&game, 1, &hand, &[chi], false);
        assert!(agari.is_none(), "{agari:?}");
    }

    #[test]
    fn junchan_and_chanta_names_and_han() {
        let game = GameStateT {
            rule: RuleT::standard(),
            ..Default::default()
        };
        // 純全帯么九（門前: 3翻, 副露: 2翻）
        let junchan_hand = [
            group(MentsuType::TYPE_SHUNTSU, 0),  // 123m
            group(MentsuType::TYPE_SHUNTSU, 6),  // 789m
            group(MentsuType::TYPE_SHUNTSU, 9),  // 123p
            group(MentsuType::TYPE_SHUNTSU, 15), // 789p
            group(MentsuType::TYPE_ATAMA, 18),   // 11s
        ];
        let closed_yaku = agari(&game, 0, &junchan_hand, &[], true).unwrap();
        assert!(
            has_yaku(&closed_yaku, "純全帯么九", 3),
            "expected 純全帯么九 3 han, got {closed_yaku:?}"
        );
        let open_yaku = agari(&game, 0, &junchan_hand[1..], &[junchan_hand[0]], true).unwrap();
        assert!(
            has_yaku(&open_yaku, "純全帯么九", 2),
            "expected 純全帯么九 2 han, got {open_yaku:?}"
        );

        // 混全帯么九（字牌あり、門前: 2翻, 副露: 1翻）
        let chanta_hand = [
            group(MentsuType::TYPE_SHUNTSU, 0),  // 123m
            group(MentsuType::TYPE_SHUNTSU, 6),  // 789m
            group(MentsuType::TYPE_SHUNTSU, 9),  // 123p
            group(MentsuType::TYPE_SHUNTSU, 15), // 789p
            group(MentsuType::TYPE_ATAMA, 27),   // 東東
        ];
        let chanta_closed = agari(&game, 0, &chanta_hand, &[], true).unwrap();
        assert!(
            has_yaku(&chanta_closed, "混全帯么九", 2),
            "expected 混全帯么九 2 han, got {chanta_closed:?}"
        );
        let chanta_open = agari(&game, 0, &chanta_hand[1..], &[chanta_hand[0]], true).unwrap();
        assert!(
            has_yaku(&chanta_open, "混全帯么九", 1),
            "expected 混全帯么九 1 han, got {chanta_open:?}"
        );
    }
}
