//! ヒープ割り当てゼロの高速和了（役・符・点数）計算モジュール。
//!
//! 対局中の和了判定および AI 探索の内側ループから呼ばれることを想定し、
//! `String` や `Vec` の割り当てを一切行わない。

use crate::agari::dora_pai_num;
use crate::mahjong_generated::open_mahjong::{GameStateT, MentsuType};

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
        Self::build(game_state, who, assume_riichi, false)
    }

    /// `GameStateT` から実和了判定用の `AgariContext` を構築する（実裏ドラ有効・リーチ仮定なし）。
    pub fn from_game_state_actual(game_state: &GameStateT, who: usize) -> Self {
        Self::build(game_state, who, false, true)
    }

    fn build(
        game_state: &GameStateT,
        who: usize,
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
        for m in &player.mentsu[..player.mentsu_len as usize] {
            let mtype = m.mentsu_type;
            let num = m.pai_list[0].pai_num;
            if !first_open_checked && mtype != MentsuType::TYPE_ANKAN {
                ctx.menzen = false;
                first_open_checked = true;
                let yakuhai = num >= 31 || num == 27 + bakaze || num == 27 + zikaze;
                ctx.restrict_yakuhai =
                    (!game_state.rule.enable_atozuke || game_state.rule.enable_kansaki) && !yakuhai;
            }

            // 副露のドラ・裏ドラ・赤ドラ集計
            for p in &m.pai_list[..m.pai_len as usize] {
                if p.pai_num < 34 {
                    ctx.dora_open += dora_table[p.pai_num as usize] as i32;
                    ctx.dora_open += uradora_table[p.pai_num as usize] as i32;
                    if game_state.rule.aka_type != 0 && game_state.rule.is_red(p.pai_num, p.id) {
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

    /// 翻数と符から和了点（親ベース・子ロンベース）を計算する。
    /// `mahjong_core::agari::AgariState::get_agari` と同じ式（8000 / 12000 / 16000 / 24000 / 32000 基準）。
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

    for (idx, m) in mentsu.iter().enumerate() {
        let is_agari = idx == agari_idx;
        let num = m.first;
        match m.kind {
            CompactMentsu::ATAMA => {
                dora += (ctx.dora_table[num as usize] as i32
                    + ctx.uradora_table[num as usize] as i32)
                    * 2;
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
                dora += (ctx.dora_table[num as usize] as i32
                    + ctx.uradora_table[num as usize] as i32)
                    * 3;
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
                    + ctx.dora_table[num as usize + 2] as i32
                    + ctx.uradora_table[num as usize] as i32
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

    // 役満判定
    let mut yakumans = 0;
    if n_ankou >= 4 {
        yakumans += if tanki { 2 } else { 1 };
    }
    if koutsu_z[4] + koutsu_z[5] + koutsu_z[6] == 3 {
        yakumans += 1;
    }
    let wind_k = koutsu_z[0] + koutsu_z[1] + koutsu_z[2] + koutsu_z[3];
    let wind_t = toitsu_z[0] + toitsu_z[1] + toitsu_z[2] + toitsu_z[3];
    if wind_k == 4 {
        yakumans += 2;
    } else if wind_k + wind_t >= 4 {
        yakumans += 1;
    }
    if koutsu_z.iter().chain(toitsu_z.iter()).sum::<u8>() >= 5 {
        yakumans += 1;
    }
    let green_k = koutsu_s[1] + koutsu_s[2] + koutsu_s[3] + koutsu_s[5] + koutsu_s[7] + koutsu_z[5];
    let green_t = toitsu_s[1] + toitsu_s[2] + toitsu_s[3] + toitsu_s[5] + toitsu_s[7] + toitsu_z[5];
    if green_t > 0 && shuntsu_s[1] + green_k >= 4 {
        yakumans += 1;
    }
    let chinro_k =
        koutsu_m[0] + koutsu_m[8] + koutsu_p[0] + koutsu_p[8] + koutsu_s[0] + koutsu_s[8];
    let chinro_t =
        toitsu_m[0] + toitsu_m[8] + toitsu_p[0] + toitsu_p[8] + toitsu_s[0] + toitsu_s[8];
    if chinro_t > 0 && chinro_k >= 4 {
        yakumans += 1;
    }
    if n_kantsu == 4 {
        yakumans += 1;
    }
    if yakumans > 0 {
        return Some((0, 0, yakumans));
    }

    // 通常役判定
    let mut base_han = 0;

    if ctx.menzen && (ctx.is_riichi || ctx.assume_riichi) {
        base_han += 1;
    }
    if ctx.is_ippatsu {
        base_han += 1;
    }
    if ctx.menzen && is_tsumo {
        base_han += 1;
    }
    if n_yaochu == 0 && (ctx.menzen || ctx.enable_kuitan) {
        base_han += 1;
    }
    if pinfu {
        base_han += 1;
    }

    // 一盃口・二盃口
    if ctx.menzen {
        let mut peikou = 0u8;
        for i in 0..9 {
            peikou += shuntsu_m[i] >> 1;
            peikou += shuntsu_p[i] >> 1;
            peikou += shuntsu_s[i] >> 1;
        }
        if peikou == 1 {
            base_han += 1;
        } else if peikou == 2 {
            base_han += 3;
        }
    }

    // 三色同順
    for i in 0..7 {
        if shuntsu_m[i] > 0 && shuntsu_p[i] > 0 && shuntsu_s[i] > 0 {
            base_han += if ctx.menzen { 2 } else { 1 };
            break;
        }
    }

    // 一気通貫
    if (shuntsu_m[0] > 0 && shuntsu_m[3] > 0 && shuntsu_m[6] > 0)
        || (shuntsu_p[0] > 0 && shuntsu_p[3] > 0 && shuntsu_p[6] > 0)
        || (shuntsu_s[0] > 0 && shuntsu_s[3] > 0 && shuntsu_s[6] > 0)
    {
        base_han += if ctx.menzen { 2 } else { 1 };
    }

    // 混全帯么九・純全帯么九
    if n_yaochu >= 5 && n_shuntsu > 0 {
        if n_zihai > 0 {
            base_han += if ctx.menzen { 2 } else { 1 };
        } else {
            base_han += if ctx.menzen { 3 } else { 2 };
        }
    }

    // 対々和
    if n_koutsu >= 4 {
        base_han += 2;
    }
    // 三暗刻
    if n_ankou == 3 {
        base_han += 2;
    }
    // 三槓子
    if n_kantsu == 3 {
        base_han += 2;
    }
    // 三色同刻
    for i in 0..9 {
        if koutsu_m[i] > 0 && koutsu_p[i] > 0 && koutsu_s[i] > 0 {
            base_han += 2;
            break;
        }
    }
    // 混老頭
    if n_shuntsu == 0 && n_zihai > 0 && n_yaochu >= 5 && n_koutsu == 4 {
        base_han += 2;
    }
    // 小三元
    if koutsu_z[4] + koutsu_z[5] + koutsu_z[6] == 2 && toitsu_z[4] + toitsu_z[5] + toitsu_z[6] == 1
    {
        base_han += 2;
    }

    // 混一色・清一色
    let manzu: u8 =
        shuntsu_m.iter().sum::<u8>() + koutsu_m.iter().sum::<u8>() + toitsu_m.iter().sum::<u8>();
    let pinzu: u8 =
        shuntsu_p.iter().sum::<u8>() + koutsu_p.iter().sum::<u8>() + toitsu_p.iter().sum::<u8>();
    let souzu: u8 =
        shuntsu_s.iter().sum::<u8>() + koutsu_s.iter().sum::<u8>() + toitsu_s.iter().sum::<u8>();
    if n_zihai > 0 {
        if manzu + n_zihai >= 5 || pinzu + n_zihai >= 5 || souzu + n_zihai >= 5 {
            base_han += if ctx.menzen { 3 } else { 2 };
        }
    } else if manzu >= 5 || pinzu >= 5 || souzu >= 5 {
        base_han += if ctx.menzen { 6 } else { 5 };
    }

    // 役牌（後付け制限対応）
    if !ctx.restrict_yakuhai || base_han > 0 {
        if koutsu_z[ctx.bakaze as usize] == 1 {
            base_han += 1;
        }
        if koutsu_z[ctx.zikaze as usize] == 1 {
            base_han += 1;
        }
        base_han += (koutsu_z[4] + koutsu_z[5] + koutsu_z[6]) as i32;
    }

    let required = if ctx.two_han { 2 } else { 1 };
    if base_han < required {
        return None;
    }

    let total_han = base_han + dora + ctx.red_count;
    Some((total_han, fu, 0))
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
    if !ctx.menzen {
        return None;
    }
    let mut n_yaochu = 0u8;
    let mut n_zihai = 0u8;
    let mut manzu = 0u8;
    let mut pinzu = 0u8;
    let mut souzu = 0u8;
    let mut dora = 0i32;

    for &p in pairs {
        dora += (ctx.dora_table[p as usize] as i32 + ctx.uradora_table[p as usize] as i32) * 2;
        if p >= 27 {
            n_zihai += 1;
            n_yaochu += 1;
        } else {
            let r = p % 9;
            if r == 0 || r == 8 {
                n_yaochu += 1;
            }
            if p >= 18 {
                souzu += 1;
            } else if p >= 9 {
                pinzu += 1;
            } else {
                manzu += 1;
            }
        }
    }

    if n_zihai >= 7 {
        return Some((0, 0, 1));
    }

    let mut base_han = 2; // 七対子
    if ctx.is_riichi || ctx.assume_riichi {
        base_han += 1;
    }
    if ctx.is_ippatsu {
        base_han += 1;
    }
    if is_tsumo {
        base_han += 1;
    }
    if n_yaochu == 0 {
        base_han += 1; // 断么九
    }
    if n_zihai > 0 && n_yaochu >= 7 {
        base_han += 2; // 混老頭
    }
    if n_zihai > 0 {
        if manzu + n_zihai >= 7 || pinzu + n_zihai >= 7 || souzu + n_zihai >= 7 {
            base_han += 3; // 混一色
        }
    } else if manzu >= 7 || pinzu >= 7 || souzu >= 7 {
        base_han += 6; // 清一色
    }

    let total_han = base_han + dora + ctx.red_count;
    Some((total_han, 25, 0))
}

/// 国士無双の和了点を計算する。
#[inline]
pub fn score_kokushi(ctx: &AgariContext, is_13_wait: bool) -> i32 {
    if !ctx.menzen {
        return 0;
    }
    ctx.calc_score_from_han_fu(0, 0, if is_13_wait { 2 } else { 1 })
}

/// 門前14枚が九蓮宝燈（純正含む）かどうかを判定する。
#[inline]
fn is_churen_counts(counts: &[u8; 34]) -> bool {
    if counts[27..34].iter().any(|&c| c != 0) {
        return false;
    }
    let mut suit_found = None;
    for suit in 0..3 {
        let base = suit * 9;
        if counts[base..base + 9].iter().any(|&c| c > 0) {
            if suit_found.is_some() {
                return false;
            }
            suit_found = Some(base);
        }
    }
    let Some(base) = suit_found else {
        return false;
    };
    let s = &counts[base..base + 9];
    let sum: u8 = s.iter().sum();
    if sum != 14 {
        return false;
    }
    s[0] >= 3 && s[8] >= 3 && (1..8).all(|i| s[i] >= 1)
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

    // 門前なら国士無双・九蓮宝燈・七対子をチェック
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
            if let Some(pt) = pair_tile {
                let s = eval_fn(ctx, 0, 0, if pt == agari_pai { 2 } else { 1 });
                if s > best {
                    best = s;
                }
            }
        }

        if is_churen_counts(counts) {
            let s = eval_fn(ctx, 0, 0, 1);
            if s > best {
                best = s;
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
    use crate::agari::AgariBehavior;
    use crate::mahjong_generated::open_mahjong::{
        Mentsu, MentsuFlag, MentsuPai, PaiT, PlayerT, RuleT,
    };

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

    fn to_core_mentsu(cm: CompactMentsu, agari_pai: Option<u8>) -> Mentsu {
        let dummy = MentsuPai::default();
        match cm.kind {
            CompactMentsu::ATAMA => {
                let flag = if agari_pai == Some(cm.first) {
                    MentsuFlag::FLAG_AGARI
                } else {
                    MentsuFlag::FLAG_NONE
                };
                let p0 = MentsuPai::new(cm.first, 0, flag);
                let p1 = MentsuPai::new(cm.first, 0, MentsuFlag::FLAG_NONE);
                Mentsu::new(&[p0, p1, dummy, dummy], 2, MentsuType::TYPE_ATAMA)
            }
            CompactMentsu::KOUTSU => {
                let flag = if agari_pai == Some(cm.first) {
                    MentsuFlag::FLAG_AGARI
                } else {
                    MentsuFlag::FLAG_NONE
                };
                let p0 = MentsuPai::new(cm.first, 0, flag);
                let p1 = MentsuPai::new(cm.first, 0, MentsuFlag::FLAG_NONE);
                Mentsu::new(&[p0, p1, p1, dummy], 3, MentsuType::TYPE_KOUTSU)
            }
            _ => {
                let f0 = if agari_pai == Some(cm.first) {
                    MentsuFlag::FLAG_AGARI
                } else {
                    MentsuFlag::FLAG_NONE
                };
                let f1 = if agari_pai == Some(cm.first + 1) {
                    MentsuFlag::FLAG_AGARI
                } else {
                    MentsuFlag::FLAG_NONE
                };
                let f2 = if agari_pai == Some(cm.first + 2) {
                    MentsuFlag::FLAG_AGARI
                } else {
                    MentsuFlag::FLAG_NONE
                };
                let p0 = MentsuPai::new(cm.first, 0, f0);
                let p1 = MentsuPai::new(cm.first + 1, 0, f1);
                let p2 = MentsuPai::new(cm.first + 2, 0, f2);
                Mentsu::new(&[p0, p1, p2, dummy], 3, MentsuType::TYPE_SHUNTSU)
            }
        }
    }

    #[test]
    fn matches_core_standard_hands() {
        let gs = make_game_state(0, 0, 0);
        let ctx = AgariContext::from_game_state(&gs, 0, false);

        let cases: Vec<([CompactMentsu; 5], usize, u8, bool)> = vec![
            // タンヤオ平和ツモ
            (
                [
                    CompactMentsu::shuntsu(1),
                    CompactMentsu::shuntsu(10),
                    CompactMentsu::shuntsu(19),
                    CompactMentsu::shuntsu(22),
                    CompactMentsu::atama(12),
                ],
                0,
                1,
                true,
            ),
            // 役牌白のみ (ロン)
            (
                [
                    CompactMentsu::koutsu(31),
                    CompactMentsu::shuntsu(0),
                    CompactMentsu::shuntsu(10),
                    CompactMentsu::shuntsu(20),
                    CompactMentsu::atama(8),
                ],
                1,
                2,
                false,
            ),
            // 役なし (0点)
            (
                [
                    CompactMentsu::shuntsu(0),
                    CompactMentsu::shuntsu(10),
                    CompactMentsu::shuntsu(20),
                    CompactMentsu::shuntsu(21),
                    CompactMentsu::atama(8),
                ],
                0,
                1,
                false,
            ),
            // 純全帯么九
            (
                [
                    CompactMentsu::shuntsu(0),
                    CompactMentsu::shuntsu(6),
                    CompactMentsu::shuntsu(9),
                    CompactMentsu::shuntsu(15),
                    CompactMentsu::atama(18),
                ],
                0,
                1,
                false,
            ),
            // 混一色
            (
                [
                    CompactMentsu::shuntsu(0),
                    CompactMentsu::shuntsu(3),
                    CompactMentsu::koutsu(6),
                    CompactMentsu::koutsu(31),
                    CompactMentsu::atama(27),
                ],
                2,
                6,
                false,
            ),
            // 清一色 + 二盃口
            (
                [
                    CompactMentsu::shuntsu(0),
                    CompactMentsu::shuntsu(0),
                    CompactMentsu::shuntsu(3),
                    CompactMentsu::shuntsu(3),
                    CompactMentsu::atama(7),
                ],
                4,
                7,
                false,
            ),
            // 四暗刻単騎
            (
                [
                    CompactMentsu::koutsu(0),
                    CompactMentsu::koutsu(9),
                    CompactMentsu::koutsu(18),
                    CompactMentsu::koutsu(31),
                    CompactMentsu::atama(32),
                ],
                4,
                32,
                false,
            ),
        ];

        for (i, (hand, aidx, apai, is_tsumo)) in cases.iter().enumerate() {
            let fast = score_standard(&ctx, hand, *aidx, *apai, *is_tsumo);
            let core_mentsu: Vec<Mentsu> = hand
                .iter()
                .enumerate()
                .map(|(j, &m)| to_core_mentsu(m, if j == *aidx { Some(*apai) } else { None }))
                .collect();
            let agari_state = gs.get_agari(0, &core_mentsu, &[], !is_tsumo);
            let yakus = agari_state.get_yaku_list();
            let core = agari_state.get_agari(&yakus).score;
            assert_eq!(fast, core, "case {i} mismatch: fast={fast}, core={core}");
        }
    }

    #[test]
    fn matches_core_chiitoi_kokushi_churen() {
        let gs = make_game_state(0, 0, 0);
        let ctx = AgariContext::from_game_state(&gs, 0, false);

        // 七対子
        let pairs = [0, 2, 10, 12, 20, 22, 31];
        assert_eq!(score_chiitoi(&ctx, &pairs, true), 3200);

        // 国士無双
        assert_eq!(score_kokushi(&ctx, false), 32000);
        assert_eq!(score_kokushi(&ctx, true), 64000);

        // 九蓮宝燈
        let mut churen = [0u8; 34];
        churen[0] = 3;
        churen[8] = 3;
        for c in &mut churen[1..8] {
            *c = 1;
        }
        churen[4] += 1;
        assert_eq!(
            best_agari_score_from_counts(&ctx, &churen, 4, 0, true),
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
