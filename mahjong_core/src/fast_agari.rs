//! 和了の役・符・点数の計算。役の成立条件はこのモジュールだけが持つ。
//!
//! 対局の精算（[`crate::agari`]）と AI 探索の内側ループの両方から呼ばれるため、
//! `String` や `Vec` の割り当てを一切行わない。

use crate::agari::dora_pai_num;
use crate::mahjong_generated::open_mahjong::{GameStateT, Mentsu, MentsuT, MentsuType};
use crate::yaku::{Yaku, YakuSet};

/// 門前面子のコンパクト表現
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompactMentsu {
    /// 面子種別（`0`: 雀頭, `1`: 順子, `2`: 刻子）
    pub kind: u8,
    /// 先頭の牌番号（`0..34`）
    pub first: u8,
}

impl CompactMentsu {
    pub const ATAMA: u8 = 0;
    pub const SHUNTSU: u8 = 1;
    pub const KOUTSU: u8 = 2;

    #[inline]
    pub const fn atama(pai: u8) -> Self {
        Self {
            kind: Self::ATAMA,
            first: pai,
        }
    }

    #[inline]
    pub const fn shuntsu(first: u8) -> Self {
        Self {
            kind: Self::SHUNTSU,
            first,
        }
    }

    #[inline]
    pub const fn koutsu(pai: u8) -> Self {
        Self {
            kind: Self::KOUTSU,
            first: pai,
        }
    }
}

/// 役・符の判定結果。点数計算と役の一覧表示に必要な値をすべて持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandValue {
    /// 成立した役。役満が成立したときは役満だけを含む
    pub yaku: YakuSet,
    /// 役の翻数の合計（ドラを除く）。役満なら 0
    pub yaku_han: i32,
    pub dora: i32,
    pub uradora: i32,
    pub red: i32,
    /// 役満なら 0
    pub fu: i32,
    /// 役満の倍数。役満でなければ 0
    pub yakumans: i32,
}

impl HandValue {
    fn yakuman(tally: &Tally) -> Self {
        Self {
            yaku: tally.yaku,
            yaku_han: 0,
            dora: 0,
            uradora: 0,
            red: 0,
            fu: 0,
            yakumans: -tally.han,
        }
    }

    /// ドラを含む翻数。役満なら 0。
    #[inline]
    pub const fn han(&self) -> i32 {
        self.yaku_han + self.dora + self.uradora + self.red
    }

    #[inline]
    const fn han_fu(&self) -> (i32, i32, i32) {
        (self.han(), self.fu, self.yakumans)
    }
}

/// 成立した役と翻数を一緒に積み上げる。役満は倍数を負で数える。
struct Tally {
    menzen: bool,
    yaku: YakuSet,
    han: i32,
}

impl Tally {
    #[inline]
    fn new(menzen: bool) -> Self {
        Self {
            menzen,
            yaku: YakuSet::default(),
            han: 0,
        }
    }

    #[inline]
    fn add_if(&mut self, cond: bool, yaku: Yaku) {
        if cond {
            self.yaku.insert(yaku);
            self.han += yaku.han(self.menzen);
        }
    }

    /// 手の形によらない役。
    #[inline]
    fn add_situational(&mut self, ctx: &AgariContext, is_tsumo: bool) {
        self.add_if(
            self.menzen && (ctx.is_riichi || ctx.assume_riichi),
            Yaku::Riichi,
        );
        self.add_if(ctx.is_ippatsu, Yaku::Ippatsu);
        self.add_if(self.menzen && is_tsumo, Yaku::MenzenTsumo);
    }
}

/// 赤5の牌番号（5m=4, 5p=13, 5s=22）を配列スロットへ変換
#[inline]
fn red_slot(pai_num: u8) -> Option<usize> {
    match pai_num {
        4 => Some(0),
        13 => Some(1),
        22 => Some(2),
        _ => None,
    }
}

/// 副露および局面ルールの事前集計データ
#[derive(Debug, Clone, Copy)]
pub struct AgariContext {
    pub menzen: bool,
    pub fu_open: i32,
    pub shuntsu_m: [u8; 9],
    pub shuntsu_p: [u8; 9],
    pub shuntsu_s: [u8; 9],
    pub koutsu_m: [u8; 9],
    pub koutsu_p: [u8; 9],
    pub koutsu_s: [u8; 9],
    pub koutsu_z: [u8; 7],
    pub n_shuntsu_open: u8,
    /// 副露の刻子の数。槓子（暗槓を含む）も数える。
    pub n_koutsu_open: u8,
    pub n_ankou_open: u8,
    pub n_kantsu_open: u8,
    pub n_yaochu_open: u8,
    pub n_zihai_open: u8,
    pub dora_open: i32,
    pub uradora_open: i32,
    pub red_count: i32,
    /// 手牌にある赤5の枚数（0: 5m, 1: 5p, 2: 5s）
    pub red_in_hand: [u8; 3],
    /// 副露にある赤5の合計枚数
    pub red_open: i32,
    pub dora_table: [u8; 34],
    /// 実和了判定用の裏ドラ集計テーブル（AI探索用ではすべて0）
    pub uradora_table: [u8; 34],
    pub bakaze: u8,
    pub zikaze: u8,
    pub enable_kuitan: bool,
    pub kiriage: bool,
    pub two_han: bool,
    pub disable_pinfu_tsumo: bool,
    pub restrict_yakuhai: bool,
    /// 門前時にリーチ1翻を仮定するかどうか（AI探索用）
    pub assume_riichi: bool,
    /// すでに立直中かどうか
    pub is_riichi: bool,
    /// 一発が成立するかどうか
    pub is_ippatsu: bool,
    /// 親かどうか（点数計算用）
    pub is_oya: bool,
}

impl AgariContext {
    /// `GameStateT` から手番プレイヤー用の `AgariContext` を構築する（AI探索用・裏ドラ非参照）。
    pub fn from_game_state(game_state: &GameStateT, who: usize, assume_riichi: bool) -> Self {
        Self::build(
            game_state,
            who,
            own_melds(game_state, who),
            assume_riichi,
            false,
        )
    }

    /// `GameStateT` から実和了判定用の `AgariContext` を構築する（実裏ドラ有効・リーチ仮定なし）。
    pub fn from_game_state_actual(game_state: &GameStateT, who: usize) -> Self {
        Self::with_melds_actual(game_state, who, own_melds(game_state, who))
    }

    /// 副露を `melds` で与える [`Self::from_game_state_actual`]。
    pub(crate) fn with_melds_actual(
        game_state: &GameStateT,
        who: usize,
        melds: impl Iterator<Item = Mentsu>,
    ) -> Self {
        Self::build(game_state, who, melds, false, true)
    }

    fn build(
        game_state: &GameStateT,
        who: usize,
        melds: impl Iterator<Item = Mentsu>,
        assume_riichi: bool,
        include_uradora: bool,
    ) -> Self {
        let player = &game_state.players[who];
        let bakaze = game_state.bakaze as u8;
        let zikaze = game_state.get_zikaze(who) as u8;

        let mut dora_table = [0u8; 34];
        for d in game_state.get_dora() {
            if d.pai_num < 34 {
                let target = dora_pai_num(d.pai_num) as usize;
                if target < 34 {
                    dora_table[target] += 1;
                }
            }
        }

        let mut uradora_table = [0u8; 34];
        if include_uradora && player.is_riichi {
            let uradora_pais = match game_state.rule.uradora_type {
                1 => {
                    let all = game_state.get_uradora();
                    &all[..all.len().min(1)]
                }
                2.. => game_state.get_uradora(),
                _ => &[],
            };
            for d in uradora_pais {
                if d.pai_num < 34 {
                    let target = dora_pai_num(d.pai_num) as usize;
                    if target < 34 {
                        uradora_table[target] += 1;
                    }
                }
            }
        }

        let mut ctx = Self {
            menzen: true,
            fu_open: 0,
            shuntsu_m: [0; 9],
            shuntsu_p: [0; 9],
            shuntsu_s: [0; 9],
            koutsu_m: [0; 9],
            koutsu_p: [0; 9],
            koutsu_s: [0; 9],
            koutsu_z: [0; 7],
            n_shuntsu_open: 0,
            n_koutsu_open: 0,
            n_ankou_open: 0,
            n_kantsu_open: 0,
            n_yaochu_open: 0,
            n_zihai_open: 0,
            dora_open: 0,
            uradora_open: 0,
            red_count: 0,
            red_in_hand: [0; 3],
            red_open: 0,
            dora_table,
            uradora_table,
            bakaze,
            zikaze,
            enable_kuitan: game_state.rule.enable_kuitan,
            kiriage: game_state.rule.enable_kiriage,
            two_han: game_state.rule.enable_ryanhan_shibari && game_state.tsumobou >= 5,
            disable_pinfu_tsumo: game_state.rule.disable_pinfu_tsumo,
            restrict_yakuhai: false,
            assume_riichi,
            is_riichi: player.is_riichi,
            is_ippatsu: player.is_ippatsu,
            is_oya: zikaze == 0,
        };

        // 暗槓を除く最初の鳴きが役牌なら、後付けなしでも役が確定する
        let mut first_open_checked = false;
        for m in melds {
            let mtype = m.mentsu_type();
            let num = m.pai_list().get(0).pai_num();
            if !first_open_checked && mtype != MentsuType::TYPE_ANKAN {
                ctx.menzen = false;
                first_open_checked = true;
                let yakuhai = num >= 31 || num == 27 + bakaze || num == 27 + zikaze;
                ctx.restrict_yakuhai =
                    (!game_state.rule.enable_atozuke || game_state.rule.enable_kansaki) && !yakuhai;
            }

            // 副露のドラ・裏ドラ・赤ドラ集計
            for p in m.pai_list().iter().take(m.pai_len() as usize) {
                if p.pai_num() < 34 {
                    ctx.dora_open += dora_table[p.pai_num() as usize] as i32;
                    ctx.uradora_open += uradora_table[p.pai_num() as usize] as i32;
                    if game_state.rule.is_red(p.pai_num(), p.id()) {
                        ctx.red_count += 1;
                        ctx.red_open += 1;
                    }
                }
            }

            match mtype {
                MentsuType::TYPE_ANKAN => {
                    ctx.n_kantsu_open += 1;
                    ctx.n_koutsu_open += 1;
                    ctx.n_ankou_open += 1;
                    ctx.add_koutsu(num, 16);
                }
                MentsuType::TYPE_MINKAN => {
                    ctx.n_kantsu_open += 1;
                    ctx.n_koutsu_open += 1;
                    ctx.add_koutsu(num, 8);
                }
                MentsuType::TYPE_KOUTSU => {
                    ctx.n_koutsu_open += 1;
                    ctx.add_koutsu(num, 2);
                }
                MentsuType::TYPE_SHUNTSU => {
                    ctx.n_shuntsu_open += 1;
                    if num >= 18 {
                        ctx.shuntsu_s[(num % 9) as usize] += 1;
                        if num == 18 || num == 24 {
                            ctx.n_yaochu_open += 1;
                        }
                    } else if num >= 9 {
                        ctx.shuntsu_p[(num % 9) as usize] += 1;
                        if num == 9 || num == 15 {
                            ctx.n_yaochu_open += 1;
                        }
                    } else {
                        ctx.shuntsu_m[(num % 9) as usize] += 1;
                        if num == 0 || num == 6 {
                            ctx.n_yaochu_open += 1;
                        }
                    }
                }
                _ => {}
            }
        }

        // 手牌中の赤ドラ集計
        if game_state.rule.aka_type != 0 {
            for p in &player.tehai[..player.tehai_len as usize] {
                if p.pai_num < 34 && game_state.rule.is_red(p.pai_num, p.id) {
                    ctx.red_count += 1;
                    if let Some(slot) = red_slot(p.pai_num) {
                        ctx.red_in_hand[slot] += 1;
                    }
                }
            }
            if player.tsumohai.pai_num < 34
                && game_state
                    .rule
                    .is_red(player.tsumohai.pai_num, player.tsumohai.id)
            {
                ctx.red_count += 1;
                if let Some(slot) = red_slot(player.tsumohai.pai_num) {
                    ctx.red_in_hand[slot] += 1;
                }
            }
        }

        ctx
    }

    /// 指定された完成形の牌カウントに含まれる赤ドラ枚数を返す（副露分＋手牌の赤5のうち残る分）。
    #[inline]
    pub fn red_count_for_hand(&self, target_counts: &[u8; 34]) -> i32 {
        let mut red = self.red_open;
        red += target_counts[4].min(self.red_in_hand[0]) as i32;
        red += target_counts[13].min(self.red_in_hand[1]) as i32;
        red += target_counts[22].min(self.red_in_hand[2]) as i32;
        red
    }

    #[inline]
    fn add_koutsu(&mut self, num: u8, mut fu: i32) {
        if num >= 27 {
            fu *= 2;
            self.n_zihai_open += 1;
            self.n_yaochu_open += 1;
            self.koutsu_z[(num - 27) as usize] += 1;
        } else if num >= 18 {
            if num == 18 || num == 26 {
                fu *= 2;
                self.n_yaochu_open += 1;
            }
            self.koutsu_s[(num % 9) as usize] += 1;
        } else if num >= 9 {
            if num == 9 || num == 17 {
                fu *= 2;
                self.n_yaochu_open += 1;
            }
            self.koutsu_p[(num % 9) as usize] += 1;
        } else {
            if num == 0 || num == 8 {
                fu *= 2;
                self.n_yaochu_open += 1;
            }
            self.koutsu_m[(num % 9) as usize] += 1;
        }
        self.fu_open += fu;
    }

    /// 和了に必要な、ドラを除く翻数。
    #[inline]
    fn required_han(&self) -> i32 {
        if self.two_han {
            2
        } else {
            1
        }
    }

    /// 翻数と符から和了点を計算する（子のロンの額。満貫は 8000）。
    #[inline]
    pub fn calc_score_from_han_fu(&self, han: i32, fu: i32, yakumans: i32) -> i32 {
        if yakumans > 0 {
            return 32000 * yakumans;
        }
        if han >= 13 {
            32000
        } else if han >= 11 {
            24000
        } else if han >= 8 {
            16000
        } else if han >= 6 {
            12000
        } else if self.kiriage && matches!((han, fu), (4, 30) | (3, 60)) {
            8000
        } else {
            let base = (((fu << (4 + han)) + 99) / 100) * 100;
            8000.min(base)
        }
    }
}

/// 席 `who` がさらしている副露。
fn own_melds(game_state: &GameStateT, who: usize) -> impl Iterator<Item = Mentsu> + '_ {
    let player = &game_state.players[who];
    player.mentsu[..player.mentsu_len as usize]
        .iter()
        .map(MentsuT::pack)
}

/// 通常手（4面子1雀頭）の和了点を計算する。
#[inline]
pub fn score_standard(
    ctx: &AgariContext,
    mentsu: &[CompactMentsu],
    agari_idx: usize,
    agari_pai: u8,
    is_tsumo: bool,
) -> i32 {
    match eval_standard_han_fu(ctx, mentsu, agari_idx, agari_pai, is_tsumo) {
        Some((han, fu, yakumans)) => ctx.calc_score_from_han_fu(han, fu, yakumans),
        None => 0,
    }
}

/// 通常手の `(total_han, fu, yakumans)` を計算する（役なし・縛り未達の場合は `None`）。
#[inline]
pub fn eval_standard_han_fu(
    ctx: &AgariContext,
    mentsu: &[CompactMentsu],
    agari_idx: usize,
    agari_pai: u8,
    is_tsumo: bool,
) -> Option<(i32, i32, i32)> {
    eval_standard(ctx, mentsu, agari_idx, agari_pai, is_tsumo).map(|v| v.han_fu())
}

/// 通常手の役と符を判定する（役なし・縛り未達の場合は `None`）。
///
/// `mentsu` は門前部分だけで、副露は `ctx` が持つ。`agari_idx` は和了牌を含む組の番号。
#[inline]
pub fn eval_standard(
    ctx: &AgariContext,
    mentsu: &[CompactMentsu],
    agari_idx: usize,
    agari_pai: u8,
    is_tsumo: bool,
) -> Option<HandValue> {
    let mut shuntsu_m = ctx.shuntsu_m;
    let mut shuntsu_p = ctx.shuntsu_p;
    let mut shuntsu_s = ctx.shuntsu_s;
    let mut koutsu_m = ctx.koutsu_m;
    let mut koutsu_p = ctx.koutsu_p;
    let mut koutsu_s = ctx.koutsu_s;
    let mut koutsu_z = ctx.koutsu_z;
    let mut toitsu_m = [0u8; 9];
    let mut toitsu_p = [0u8; 9];
    let mut toitsu_s = [0u8; 9];
    let mut toitsu_z = [0u8; 7];

    let mut n_shuntsu = ctx.n_shuntsu_open;
    let mut n_koutsu = ctx.n_koutsu_open;
    let mut n_ankou = ctx.n_ankou_open;
    let n_kantsu = ctx.n_kantsu_open;
    let mut n_yaochu = ctx.n_yaochu_open;
    let mut n_zihai = ctx.n_zihai_open;
    let mut fu = 20 + ctx.fu_open;
    let mut tanki = false;
    let mut dora = ctx.dora_open;
    let mut uradora = ctx.uradora_open;

    for (idx, m) in mentsu.iter().enumerate() {
        let is_agari = idx == agari_idx;
        let num = m.first;
        match m.kind {
            CompactMentsu::ATAMA => {
                dora += ctx.dora_table[num as usize] as i32 * 2;
                uradora += ctx.uradora_table[num as usize] as i32 * 2;
                if is_agari {
                    tanki = true;
                    fu += 2;
                }
                if num >= 27 {
                    let zi = (num - 27) as usize;
                    if zi as u8 == ctx.bakaze {
                        fu += 2;
                    }
                    if zi as u8 == ctx.zikaze {
                        fu += 2;
                    }
                    if num >= 31 {
                        fu += 2;
                    }
                    n_zihai += 1;
                    n_yaochu += 1;
                    toitsu_z[zi] += 1;
                } else if num >= 18 {
                    let r = (num - 18) as usize;
                    toitsu_s[r] += 1;
                    if r == 0 || r == 8 {
                        n_yaochu += 1;
                    }
                } else if num >= 9 {
                    let r = (num - 9) as usize;
                    toitsu_p[r] += 1;
                    if r == 0 || r == 8 {
                        n_yaochu += 1;
                    }
                } else {
                    let r = num as usize;
                    toitsu_m[r] += 1;
                    if r == 0 || r == 8 {
                        n_yaochu += 1;
                    }
                }
            }
            CompactMentsu::KOUTSU => {
                dora += ctx.dora_table[num as usize] as i32 * 3;
                uradora += ctx.uradora_table[num as usize] as i32 * 3;
                n_koutsu += 1;
                // ロン牌で完成した刻子は明刻として扱う
                let is_ankou = is_tsumo || !is_agari;
                n_ankou += u8::from(is_ankou);
                let mut mfu = if is_ankou { 4 } else { 2 };
                if num >= 27 {
                    mfu *= 2;
                    n_zihai += 1;
                    n_yaochu += 1;
                    koutsu_z[(num - 27) as usize] += 1;
                } else if num >= 18 {
                    let r = (num - 18) as usize;
                    if r == 0 || r == 8 {
                        mfu *= 2;
                        n_yaochu += 1;
                    }
                    koutsu_s[r] += 1;
                } else if num >= 9 {
                    let r = (num - 9) as usize;
                    if r == 0 || r == 8 {
                        mfu *= 2;
                        n_yaochu += 1;
                    }
                    koutsu_p[r] += 1;
                } else {
                    let r = num as usize;
                    if r == 0 || r == 8 {
                        mfu *= 2;
                        n_yaochu += 1;
                    }
                    koutsu_m[r] += 1;
                }
                fu += mfu;
            }
            _ => {
                // SHUNTSU
                dora += ctx.dora_table[num as usize] as i32
                    + ctx.dora_table[num as usize + 1] as i32
                    + ctx.dora_table[num as usize + 2] as i32;
                uradora += ctx.uradora_table[num as usize] as i32
                    + ctx.uradora_table[num as usize + 1] as i32
                    + ctx.uradora_table[num as usize + 2] as i32;
                n_shuntsu += 1;
                if is_agari {
                    let pos = agari_pai.wrapping_sub(num);
                    let r = num % 9;
                    if pos == 1 || (pos == 2 && r == 0) || (pos == 0 && r == 6) {
                        fu += 2;
                    }
                }
                if num >= 18 {
                    let r = (num - 18) as usize;
                    shuntsu_s[r] += 1;
                    if r == 0 || r == 6 {
                        n_yaochu += 1;
                    }
                } else if num >= 9 {
                    let r = (num - 9) as usize;
                    shuntsu_p[r] += 1;
                    if r == 0 || r == 6 {
                        n_yaochu += 1;
                    }
                } else {
                    let r = num as usize;
                    shuntsu_m[r] += 1;
                    if r == 0 || r == 6 {
                        n_yaochu += 1;
                    }
                }
            }
        }
    }

    // 平和判定と符丸め
    let pinfu = ctx.menzen && fu == 20 && (!is_tsumo || !ctx.disable_pinfu_tsumo);
    if is_tsumo {
        if !pinfu {
            fu += 2;
        }
    } else if ctx.menzen {
        fu += 10;
    } else if fu == 20 {
        fu = 30;
    }
    fu = ((fu + 9) / 10) * 10;

    let blocks = |suit: [&[u8; 9]; 3]| -> u8 { suit.into_iter().flatten().sum() };
    let suits = [
        [&shuntsu_m, &koutsu_m, &toitsu_m],
        [&shuntsu_p, &koutsu_p, &toitsu_p],
        [&shuntsu_s, &koutsu_s, &toitsu_s],
    ];
    let flush = suits.into_iter().find(|&s| blocks(s) + n_zihai >= 5);

    // 役満判定
    let mut yakuman = Tally::new(ctx.menzen);
    yakuman.add_if(n_ankou >= 4 && tanki, Yaku::SuuankouTanki);
    yakuman.add_if(n_ankou >= 4 && !tanki, Yaku::Suuankou);
    let sangen_k = koutsu_z[4] + koutsu_z[5] + koutsu_z[6];
    yakuman.add_if(sangen_k == 3, Yaku::Daisangen);
    let wind_k = koutsu_z[0] + koutsu_z[1] + koutsu_z[2] + koutsu_z[3];
    let wind_t = toitsu_z[0] + toitsu_z[1] + toitsu_z[2] + toitsu_z[3];
    yakuman.add_if(wind_k == 4, Yaku::Daisuushii);
    yakuman.add_if(wind_k == 3 && wind_t == 1, Yaku::Shousuushii);
    yakuman.add_if(n_zihai >= 5, Yaku::Tsuuiisou);
    let green_k = koutsu_s[1] + koutsu_s[2] + koutsu_s[3] + koutsu_s[5] + koutsu_s[7] + koutsu_z[5];
    let green_t = toitsu_s[1] + toitsu_s[2] + toitsu_s[3] + toitsu_s[5] + toitsu_s[7] + toitsu_z[5];
    yakuman.add_if(green_t > 0 && shuntsu_s[1] + green_k >= 4, Yaku::Ryuuiisou);
    let chinro_k =
        koutsu_m[0] + koutsu_m[8] + koutsu_p[0] + koutsu_p[8] + koutsu_s[0] + koutsu_s[8];
    let chinro_t =
        toitsu_m[0] + toitsu_m[8] + toitsu_p[0] + toitsu_p[8] + toitsu_s[0] + toitsu_s[8];
    yakuman.add_if(chinro_t > 0 && chinro_k >= 4, Yaku::Chinroutou);
    yakuman.add_if(n_kantsu == 4, Yaku::Suukantsu);
    if let (Some(suit), true) = (flush, ctx.menzen && n_zihai == 0 && n_kantsu == 0) {
        yakuman.add_if(is_chuuren(suit), Yaku::Chuuren);
    }
    if yakuman.han != 0 {
        return Some(HandValue::yakuman(&yakuman));
    }

    // 通常役判定
    let mut tally = Tally::new(ctx.menzen);
    tally.add_situational(ctx, is_tsumo);
    tally.add_if(
        n_yaochu == 0 && (ctx.menzen || ctx.enable_kuitan),
        Yaku::Tanyao,
    );
    tally.add_if(pinfu, Yaku::Pinfu);

    if ctx.menzen {
        let pairs: u8 = [&shuntsu_m, &shuntsu_p, &shuntsu_s]
            .into_iter()
            .flatten()
            .map(|n| n >> 1)
            .sum();
        tally.add_if(pairs == 1, Yaku::Iipeikou);
        tally.add_if(pairs == 2, Yaku::Ryanpeikou);
    }
    tally.add_if(
        (0..7).any(|i| shuntsu_m[i] > 0 && shuntsu_p[i] > 0 && shuntsu_s[i] > 0),
        Yaku::SanshokuDoujun,
    );
    tally.add_if(
        [&shuntsu_m, &shuntsu_p, &shuntsu_s]
            .into_iter()
            .any(|s| s[0] > 0 && s[3] > 0 && s[6] > 0),
        Yaku::Ittsu,
    );

    let all_yaochu = n_yaochu >= 5;
    tally.add_if(all_yaochu && n_shuntsu > 0 && n_zihai > 0, Yaku::Chanta);
    tally.add_if(all_yaochu && n_shuntsu > 0 && n_zihai == 0, Yaku::Junchan);
    tally.add_if(all_yaochu && n_shuntsu == 0 && n_zihai > 0, Yaku::Honroutou);

    tally.add_if(n_koutsu >= 4, Yaku::Toitoi);
    tally.add_if(n_ankou == 3, Yaku::Sanankou);
    tally.add_if(n_kantsu == 3, Yaku::Sankantsu);
    tally.add_if(
        (0..9).any(|i| koutsu_m[i] > 0 && koutsu_p[i] > 0 && koutsu_s[i] > 0),
        Yaku::SanshokuDoukou,
    );
    let sangen_t = toitsu_z[4] + toitsu_z[5] + toitsu_z[6];
    tally.add_if(sangen_k == 2 && sangen_t == 1, Yaku::Shousangen);
    tally.add_if(flush.is_some() && n_zihai > 0, Yaku::Honitsu);
    tally.add_if(flush.is_some() && n_zihai == 0, Yaku::Chinitsu);

    // 役牌（後付け制限対応）
    if !ctx.restrict_yakuhai || tally.han > 0 {
        tally.add_if(koutsu_z[ctx.bakaze as usize] == 1, Yaku::Bakaze);
        tally.add_if(koutsu_z[ctx.zikaze as usize] == 1, Yaku::Jikaze);
        tally.add_if(koutsu_z[4] == 1, Yaku::Haku);
        tally.add_if(koutsu_z[5] == 1, Yaku::Hatsu);
        tally.add_if(koutsu_z[6] == 1, Yaku::Chun);
    }

    if tally.han < ctx.required_han() {
        return None;
    }
    Some(HandValue {
        yaku: tally.yaku,
        yaku_han: tally.han,
        dora,
        uradora,
        red: ctx.red_count,
        fu,
        yakumans: 0,
    })
}

/// 一色の `[順子, 刻子, 雀頭]` が九蓮宝燈の形か。
fn is_chuuren([shuntsu, koutsu, toitsu]: [&[u8; 9]; 3]) -> bool {
    (0..9usize).all(|i| {
        let in_shuntsu: u8 = shuntsu[i.saturating_sub(2)..=i].iter().sum();
        let count = in_shuntsu + koutsu[i] * 3 + toitsu[i] * 2;
        count >= if i == 0 || i == 8 { 3 } else { 1 }
    })
}

/// 七対子の和了点を計算する。
#[inline]
pub fn score_chiitoi(ctx: &AgariContext, pairs: &[u8; 7], is_tsumo: bool) -> i32 {
    match eval_chiitoi_han_fu(ctx, pairs, is_tsumo) {
        Some((han, fu, yakumans)) => ctx.calc_score_from_han_fu(han, fu, yakumans),
        None => 0,
    }
}

/// 七対子の `(total_han, fu, yakumans)` を計算する。
#[inline]
pub fn eval_chiitoi_han_fu(
    ctx: &AgariContext,
    pairs: &[u8; 7],
    is_tsumo: bool,
) -> Option<(i32, i32, i32)> {
    eval_chiitoi(ctx, pairs, is_tsumo).map(|v| v.han_fu())
}

/// 七対子の役を判定する。門前でなければ `None`。
#[inline]
pub fn eval_chiitoi(ctx: &AgariContext, pairs: &[u8; 7], is_tsumo: bool) -> Option<HandValue> {
    if !ctx.menzen {
        return None;
    }
    let mut n_yaochu = 0u8;
    let mut n_zihai = 0u8;
    let mut suits = [0u8; 3];
    let mut dora = 0i32;
    let mut uradora = 0i32;

    for &p in pairs {
        dora += ctx.dora_table[p as usize] as i32 * 2;
        uradora += ctx.uradora_table[p as usize] as i32 * 2;
        if p >= 27 {
            n_zihai += 1;
            n_yaochu += 1;
        } else {
            n_yaochu += u8::from(matches!(p % 9, 0 | 8));
            suits[(p / 9) as usize] += 1;
        }
    }

    if n_zihai >= 7 {
        let mut yakuman = Tally::new(true);
        yakuman.add_if(true, Yaku::Tsuuiisou);
        return Some(HandValue::yakuman(&yakuman));
    }

    let mut tally = Tally::new(true);
    tally.add_situational(ctx, is_tsumo);
    tally.add_if(true, Yaku::Chiitoitsu);
    tally.add_if(n_yaochu == 0, Yaku::Tanyao);
    tally.add_if(n_yaochu >= 7, Yaku::Honroutou);
    let flush = suits.into_iter().any(|n| n + n_zihai >= 7);
    tally.add_if(flush && n_zihai > 0, Yaku::Honitsu);
    tally.add_if(flush && n_zihai == 0, Yaku::Chinitsu);

    Some(HandValue {
        yaku: tally.yaku,
        yaku_han: tally.han,
        dora,
        uradora,
        red: ctx.red_count,
        fu: 25,
        yakumans: 0,
    })
}

/// 国士無双の和了点を計算する。
#[inline]
pub fn score_kokushi(ctx: &AgariContext, is_13_wait: bool) -> i32 {
    match eval_kokushi(ctx, is_13_wait) {
        Some(v) => ctx.calc_score_from_han_fu(0, 0, v.yakumans),
        None => 0,
    }
}

/// 国士無双の役を判定する。門前でなければ `None`。
#[inline]
pub fn eval_kokushi(ctx: &AgariContext, is_13_wait: bool) -> Option<HandValue> {
    if !ctx.menzen {
        return None;
    }
    let mut yakuman = Tally::new(true);
    yakuman.add_if(is_13_wait, Yaku::Kokushi13);
    yakuman.add_if(!is_13_wait, Yaku::Kokushi);
    Some(HandValue::yakuman(&yakuman))
}

/// 14枚（または副露後の門前枚数）カウント配列からゼロアロケーションで和了分解し、
/// 任意の評価関数 `eval_fn(ctx, han, fu, yakumans)` の最大値を返す。
pub fn best_agari_value_from_counts<F>(
    ctx: &AgariContext,
    counts: &[u8; 34],
    agari_pai: u8,
    n_naki: usize,
    is_tsumo: bool,
    eval_fn: &F,
) -> f64
where
    F: Fn(&AgariContext, i32, i32, i32) -> f64,
{
    let mut best = 0.0f64;

    // 門前なら国士無双・七対子をチェック
    if n_naki == 0 {
        const YAOCHUU: [usize; 13] = [0, 8, 9, 17, 18, 26, 27, 28, 29, 30, 31, 32, 33];
        let mut kokushi_ok = true;
        let mut pair_tile = None;
        for &y in &YAOCHUU {
            if counts[y] == 0 {
                kokushi_ok = false;
                break;
            }
            if counts[y] == 2 {
                pair_tile = Some(y as u8);
            }
        }
        if kokushi_ok {
            if let Some(v) = pair_tile.and_then(|pt| eval_kokushi(ctx, pt == agari_pai)) {
                let s = eval_fn(ctx, 0, 0, v.yakumans);
                if s > best {
                    best = s;
                }
            }
        }

        let mut pairs = [0u8; 7];
        let mut p_len = 0usize;
        let mut chiitoi_ok = true;
        for (i, &c) in counts.iter().enumerate() {
            if c == 2 {
                if p_len < 7 {
                    pairs[p_len] = i as u8;
                    p_len += 1;
                } else {
                    chiitoi_ok = false;
                    break;
                }
            } else if c != 0 {
                chiitoi_ok = false;
                break;
            }
        }
        if chiitoi_ok && p_len == 7 {
            if let Some((han, fu, yakumans)) = eval_chiitoi_han_fu(ctx, &pairs, is_tsumo) {
                let s = eval_fn(ctx, han, fu, yakumans);
                if s > best {
                    best = s;
                }
            }
        }
    }

    // 通常手（4面子1雀頭）のゼロアロケーション再帰分解
    let needed_groups = 4usize.saturating_sub(n_naki);
    let mut work = *counts;
    let mut mentsu = [CompactMentsu::atama(0); 5];
    for head in 0..34 {
        if work[head] < 2 {
            continue;
        }
        work[head] -= 2;
        mentsu[0] = CompactMentsu::atama(head as u8);
        decompose_standard(
            ctx,
            &mut work,
            &mut mentsu,
            1,
            needed_groups + 1,
            0,
            agari_pai,
            is_tsumo,
            eval_fn,
            &mut best,
        );
        work[head] += 2;
    }

    best
}

/// 14枚（または副露後の門前枚数）カウント配列からゼロアロケーションで和了分解し、
/// 最高の和了点を返す。
pub fn best_agari_score_from_counts(
    ctx: &AgariContext,
    counts: &[u8; 34],
    agari_pai: u8,
    n_naki: usize,
    is_tsumo: bool,
) -> i32 {
    best_agari_value_from_counts(ctx, counts, agari_pai, n_naki, is_tsumo, &|c, h, f, y| {
        c.calc_score_from_han_fu(h, f, y) as f64
    }) as i32
}

#[allow(clippy::too_many_arguments)]
fn decompose_standard<F>(
    ctx: &AgariContext,
    work: &mut [u8; 34],
    mentsu: &mut [CompactMentsu; 5],
    depth: usize,
    total_len: usize,
    start: usize,
    agari_pai: u8,
    is_tsumo: bool,
    eval_fn: &F,
    best: &mut f64,
) where
    F: Fn(&AgariContext, i32, i32, i32) -> f64,
{
    if depth == total_len {
        for idx in 0..total_len {
            let m = mentsu[idx];
            let contains = match m.kind {
                CompactMentsu::ATAMA | CompactMentsu::KOUTSU => m.first == agari_pai,
                _ => agari_pai >= m.first && agari_pai <= m.first + 2,
            };
            if contains {
                if let Some((han, fu, yakumans)) =
                    eval_standard_han_fu(ctx, &mentsu[..total_len], idx, agari_pai, is_tsumo)
                {
                    let s = eval_fn(ctx, han, fu, yakumans);
                    if s > *best {
                        *best = s;
                    }
                }
            }
        }
        return;
    }

    let mut pos = start;
    while pos < 34 && work[pos] == 0 {
        pos += 1;
    }
    if pos >= 34 {
        return;
    }

    // 刻子
    if work[pos] >= 3 {
        work[pos] -= 3;
        mentsu[depth] = CompactMentsu::koutsu(pos as u8);
        decompose_standard(
            ctx,
            work,
            mentsu,
            depth + 1,
            total_len,
            pos,
            agari_pai,
            is_tsumo,
            eval_fn,
            best,
        );
        work[pos] += 3;
    }

    // 順子（数牌かつ r <= 6）
    if pos < 27 && pos % 9 <= 6 && work[pos + 1] > 0 && work[pos + 2] > 0 {
        work[pos] -= 1;
        work[pos + 1] -= 1;
        work[pos + 2] -= 1;
        mentsu[depth] = CompactMentsu::shuntsu(pos as u8);
        decompose_standard(
            ctx,
            work,
            mentsu,
            depth + 1,
            total_len,
            pos,
            agari_pai,
            is_tsumo,
            eval_fn,
            best,
        );
        work[pos] += 1;
        work[pos + 1] += 1;
        work[pos + 2] += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mahjong_generated::open_mahjong::{PaiT, PlayerT, RuleT};

    fn make_game_state(bakaze: u32, oya: u32, teban: u32) -> GameStateT {
        GameStateT {
            players: [
                PlayerT::default(),
                PlayerT::default(),
                PlayerT::default(),
                PlayerT::default(),
            ],
            bakaze,
            oya,
            teban,
            rule: RuleT::standard(),
            ..Default::default()
        }
    }

    #[test]
    fn standard_hands() {
        use CompactMentsu as M;
        use Yaku::*;
        // 東場の親。点数は子のロンの額で返る
        let gs = make_game_state(0, 0, 0);
        let ctx = AgariContext::from_game_state(&gs, 0, false);

        // (手, 和了牌を含む組, 和了牌, ツモ, 役, 符, 点数)
        type Case = (
            [CompactMentsu; 5],
            usize,
            u8,
            bool,
            &'static [Yaku],
            i32,
            i32,
        );
        let cases: [Case; 6] = [
            // 234萬・234筒・234索・567索・44筒、2萬ツモ
            (
                [
                    M::shuntsu(1),
                    M::shuntsu(10),
                    M::shuntsu(19),
                    M::shuntsu(22),
                    M::atama(12),
                ],
                0,
                1,
                true,
                &[MenzenTsumo, Tanyao, Pinfu, SanshokuDoujun],
                20,
                8000,
            ),
            // 白白白・123萬・234筒・345索・99萬、3萬ロン
            (
                [
                    M::koutsu(31),
                    M::shuntsu(0),
                    M::shuntsu(10),
                    M::shuntsu(20),
                    M::atama(8),
                ],
                1,
                2,
                false,
                &[Haku],
                40,
                1300,
            ),
            // 123萬・789萬・123筒・789筒・11索、2萬ロン
            (
                [
                    M::shuntsu(0),
                    M::shuntsu(6),
                    M::shuntsu(9),
                    M::shuntsu(15),
                    M::atama(18),
                ],
                0,
                1,
                false,
                &[Junchan],
                40,
                5200,
            ),
            // 123456777萬・白白白・東東、7萬ロン（明刻 2 + 暗刻 8 + 連風の雀頭 4）
            (
                [
                    M::shuntsu(0),
                    M::shuntsu(3),
                    M::koutsu(6),
                    M::koutsu(31),
                    M::atama(27),
                ],
                2,
                6,
                false,
                &[Honitsu, Haku],
                50,
                8000,
            ),
            // 11223344556688萬、8萬ロン
            (
                [
                    M::shuntsu(0),
                    M::shuntsu(0),
                    M::shuntsu(3),
                    M::shuntsu(3),
                    M::atama(7),
                ],
                4,
                7,
                false,
                &[Ryanpeikou, Chinitsu],
                40,
                16000,
            ),
            // 111萬・111筒・111索・白白白・發發、發ロン
            (
                [
                    M::koutsu(0),
                    M::koutsu(9),
                    M::koutsu(18),
                    M::koutsu(31),
                    M::atama(32),
                ],
                4,
                32,
                false,
                &[SuuankouTanki],
                0,
                64000,
            ),
        ];
        for (hand, idx, pai, is_tsumo, yaku, fu, score) in cases {
            let value = eval_standard(&ctx, &hand, idx, pai, is_tsumo).unwrap();
            assert_eq!(value.yaku.iter().collect::<Vec<_>>(), yaku, "{hand:?}");
            assert_eq!(value.fu, fu, "{hand:?}");
            assert_eq!(
                score_standard(&ctx, &hand, idx, pai, is_tsumo),
                score,
                "{hand:?}"
            );
        }

        // 123萬・234筒・345索・456索・99萬: 役なし
        let hand = [
            M::shuntsu(0),
            M::shuntsu(10),
            M::shuntsu(20),
            M::shuntsu(21),
            M::atama(8),
        ];
        assert_eq!(eval_standard(&ctx, &hand, 0, 1, false), None);
        assert_eq!(score_standard(&ctx, &hand, 0, 1, false), 0);
    }

    #[test]
    fn chiitoi_kokushi_chuuren() {
        let gs = make_game_state(0, 0, 0);
        let ctx = AgariContext::from_game_state(&gs, 0, false);

        // 七対子
        let pairs = [0, 2, 10, 12, 20, 22, 31];
        assert_eq!(score_chiitoi(&ctx, &pairs, true), 3200);

        // 国士無双
        assert_eq!(score_kokushi(&ctx, false), 32000);
        assert_eq!(score_kokushi(&ctx, true), 64000);

        // 九蓮宝燈
        let mut chuuren = [0u8; 34];
        chuuren[0] = 3;
        chuuren[8] = 3;
        for c in &mut chuuren[1..8] {
            *c = 1;
        }
        chuuren[4] += 1;
        assert_eq!(
            best_agari_score_from_counts(&ctx, &chuuren, 4, 0, true),
            32000
        );
    }

    #[test]
    fn actual_context_includes_uradora_only_when_riichi() {
        let mut gs = make_game_state(0, 0, 0);
        gs.rule.uradora_type = 1;
        // 裏ドラ表示牌 1m -> 裏ドラ 2m (1)
        gs.copy_uradora(&[PaiT {
            pai_num: 0,
            ..Default::default()
        }]);
        let mut hand = [0u8; 34];
        // 234m 234p 234s 567s 55p
        for t in [1, 2, 3, 10, 11, 12, 19, 20, 21, 22, 23, 24] {
            hand[t] = 1;
        }
        hand[13] = 2;

        // 非リーチ: タンヤオ+ツモ = 2翻30符(平和なし? 234mで4m待ちなら234m234p... 2m待ちで両面ではない)
        let ctx_no_riichi = AgariContext::from_game_state_actual(&gs, 0);
        let s_no_riichi = best_agari_score_from_counts(&ctx_no_riichi, &hand, 2, 0, true);

        // リーチ: 立直+タンヤオ+ツモ+裏ドラ(2m) = 4翻30符以上
        gs.players[0].is_riichi = true;
        let ctx_riichi = AgariContext::from_game_state_actual(&gs, 0);
        let s_riichi = best_agari_score_from_counts(&ctx_riichi, &hand, 2, 0, true);
        assert!(
            s_riichi > s_no_riichi,
            "expected riichi+uradora ({s_riichi}) > no_riichi ({s_no_riichi})"
        );
        // AI探索用は裏ドラを見ない
        let ctx_ai = AgariContext::from_game_state(&gs, 0, false);
        assert_eq!(ctx_ai.uradora_table[1], 0);
        assert_eq!(ctx_riichi.uradora_table[1], 1);
    }
}
