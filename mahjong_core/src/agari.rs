use anyhow::bail;

use crate::mahjong_generated::open_mahjong::{
    GameStateT, Mentsu, MentsuFlag, MentsuType, Pai, PlayerT,
};

#[derive(Default, Debug)]
pub struct Shuntsu {
    m: [i32; 9],
    p: [i32; 9],
    s: [i32; 9],
}

#[derive(Default, Debug)]
pub struct Koutsu {
    m: [i32; 9],
    p: [i32; 9],
    s: [i32; 9],
    z: [i32; 7],
}

#[derive(Default, Debug)]
pub struct AgariState {
    pub fu: i32,
    pub menzen: bool,
    pub tsumo: bool,
    pub shuntsu: Shuntsu,
    pub koutsu: Koutsu,
    pub toitsu: Koutsu,
    pub n_toitsu: i32,
    pub n_shuntsu: i32,
    /// 刻子の数。槓子も含む。
    pub n_koutsu: i32,
    pub n_ankou: i32,
    pub n_kantsu: i32,
    pub n_yaochu: i32,
    pub n_zihai: i32,
    pub tanki: bool,
    pub pinfu: bool,
    pub enable_kuitan: bool,
    pub kiriage: bool,
    pub two_han: bool,
    pub restrict_yakuhai: bool,
    pub kokushi: bool,
    pub churen: bool,
    pub bakaze: u32,
    pub zikaze: u32,
}

#[derive(Default, Debug, Clone)]
pub struct Agari {
    pub score: i32,
    pub fu: i32,
    pub han: i32,
    pub yaku: Vec<(String, i32)>, // 役名, 飜数
}

/// 和了牌を含む組か。雀頭なら単騎待ち、刻子ならシャンポン待ちになる。
fn has_agari_pai(mentsu: &Mentsu) -> bool {
    mentsu
        .pai_list()
        .iter()
        .take(mentsu.pai_len() as usize)
        .any(|x| x.flag() == MentsuFlag::FLAG_AGARI)
}

fn is_kanchan(mentsu: &Mentsu) -> bool {
    let index = mentsu
        .pai_list()
        .iter()
        .take(mentsu.pai_len() as usize)
        .enumerate()
        .find(|(_, x)| x.flag() == MentsuFlag::FLAG_AGARI);

    if let Some((idx, _)) = index {
        if idx == 1 {
            return true;
        }
    }

    false
}

fn is_penchan(mentsu: &Mentsu) -> bool {
    let index = mentsu
        .pai_list()
        .iter()
        .take(mentsu.pai_len() as usize)
        .enumerate()
        .find(|(_, x)| x.flag() == MentsuFlag::FLAG_AGARI);

    if let Some((idx, pai)) = index {
        if (idx == 2 && (pai.pai_num() % 9) == 2) || (idx == 0 && (pai.pai_num() % 9) == 6) {
            return true;
        }
    }

    false
}

pub trait AgariBehavior {
    fn get_agari(&self, who: usize, mentsu: &[Mentsu], fulo: &[Mentsu], is_ron: bool)
        -> AgariState;
    fn get_condition_yaku(&self, who: usize, state: &AgariState) -> Vec<(String, i32)>;
    fn get_dora_yaku(
        &self,
        who: usize,
        mentsu: &[Mentsu],
        fulo: &[Mentsu],
        nukidora: usize,
    ) -> Vec<(String, i32)>;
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

// 状態役
fn is_riichi(_state: &AgariState, player: &PlayerT) -> Option<(String, i32)> {
    if player.is_riichi {
        Some(("立直".to_string(), 1))
    } else {
        None
    }
}

fn is_ippatsu(_state: &AgariState, player: &PlayerT) -> Option<(String, i32)> {
    if player.is_ippatsu {
        Some(("一発".to_string(), 1))
    } else {
        None
    }
}

impl AgariBehavior for GameStateT {
    fn get_agari(
        &self,
        who: usize,
        mentsu: &[Mentsu],
        fulo: &[Mentsu],
        is_ron: bool,
    ) -> AgariState {
        let mut agari = AgariState {
            fu: 20,
            menzen: true,
            tsumo: !is_ron,
            shuntsu: Default::default(),
            koutsu: Default::default(),
            toitsu: Default::default(),
            n_toitsu: 0,
            n_shuntsu: 0,
            n_koutsu: 0,
            n_ankou: 0,
            n_kantsu: 0,
            n_yaochu: 0,
            n_zihai: 0,
            kokushi: false,
            churen: false,
            tanki: false,
            pinfu: false,
            enable_kuitan: self.rule.enable_kuitan,
            kiriage: self.rule.enable_kiriage,
            two_han: self.rule.enable_ryanhan_shibari && self.tsumobou >= 5,
            restrict_yakuhai: false,
            bakaze: self.bakaze,
            zikaze: self.get_zikaze(who),
        };

        // 暗槓を除く最初の鳴きが役牌なら、後付けなしでも役が確定する。
        if let Some(first) = fulo
            .iter()
            .find(|m| m.mentsu_type() != MentsuType::TYPE_ANKAN)
        {
            agari.menzen = false;
            let n = first.pai_list().get(0).pai_num();
            let yakuhai = n >= 31 || n == 27 + self.bakaze as u8 || n == 27 + agari.zikaze as u8;
            agari.restrict_yakuhai =
                (!self.rule.enable_atozuke || self.rule.enable_kansaki) && !yakuhai;
        }

        // 国士無双の判定
        if mentsu.len() == 13 && fulo.is_empty() {
            agari.kokushi = true;
            agari.fu = 0;
            // 13面待ちの判定: あがり牌が雀頭（ペア）を構成している場合
            if mentsu
                .iter()
                .any(|m| m.mentsu_type() == MentsuType::TYPE_ATAMA && has_agari_pai(m))
            {
                agari.tanki = true;
            }
            return agari;
        }

        for item in mentsu {
            match item.mentsu_type() {
                MentsuType::TYPE_ATAMA => {
                    let num = item.pai_list().get(0).pai_num();
                    agari.n_toitsu += 1;
                    if has_agari_pai(item) {
                        agari.tanki = true;
                        agari.fu += 2;
                    }
                    if num >= 27 {
                        if (num - 27) == self.bakaze as u8 {
                            agari.fu += 2;
                        }
                        if (num - 27) == agari.zikaze as u8 {
                            agari.fu += 2;
                        }
                        if num >= 31 {
                            agari.fu += 2;
                        }

                        agari.n_zihai += 1;
                        agari.n_yaochu += 1;
                        agari.toitsu.z[(num - 27) as usize] += 1;
                    } else if num >= 18 {
                        agari.toitsu.s[(num % 9) as usize] += 1;
                    } else if num >= 9 {
                        agari.toitsu.p[(num % 9) as usize] += 1;
                    } else {
                        agari.toitsu.m[(num % 9) as usize] += 1;
                    }

                    // 字牌は上で数えたため、ここでは数牌の1・9（老頭牌）だけを么九牌に数える。
                    if num < 27 && matches!(num % 9, 0 | 8) {
                        agari.n_yaochu += 1;
                    }
                }
                MentsuType::TYPE_KOUTSU => {
                    agari.n_koutsu += 1;
                    // ロン牌で完成した刻子は明刻として扱う。
                    let is_ankou = !(is_ron && has_agari_pai(item));
                    agari.n_ankou += i32::from(is_ankou);
                    let mut fu = if is_ankou { 4 } else { 2 };
                    let num = item.pai_list().get(0).pai_num();

                    if num >= 27 {
                        // 字牌
                        fu *= 2;
                        agari.n_zihai += 1;
                        agari.n_yaochu += 1;
                        agari.koutsu.z[(num - 27) as usize] += 1;
                    } else if num >= 18 {
                        // 索子
                        if num == 18 || num == 26 {
                            fu *= 2;
                            agari.n_yaochu += 1;
                        }
                        agari.koutsu.s[(num % 9) as usize] += 1;
                    } else if num >= 9 {
                        // 筒子
                        if num == 9 || num == 17 {
                            fu *= 2;
                            agari.n_yaochu += 1;
                        }
                        agari.koutsu.p[(num % 9) as usize] += 1;
                    } else {
                        // 萬子
                        if num == 0 || num == 8 {
                            fu *= 2;
                            agari.n_yaochu += 1;
                        }

                        agari.koutsu.m[(num % 9) as usize] += 1;
                    }

                    agari.fu += fu;
                }
                MentsuType::TYPE_SHUNTSU => {
                    agari.n_shuntsu += 1;
                    if is_kanchan(item) {
                        agari.fu += 2;
                    }

                    if is_penchan(item) {
                        agari.fu += 2;
                    }

                    let num = item.pai_list().get(0).pai_num();

                    if num >= 18 {
                        // 索子
                        agari.shuntsu.s[(num % 9) as usize] += 1;
                        if num == 18 || num == 24 {
                            agari.n_yaochu += 1;
                        }
                    } else if num >= 9 {
                        // 筒子
                        agari.shuntsu.p[(num % 9) as usize] += 1;
                        if num == 9 || num == 15 {
                            agari.n_yaochu += 1;
                        }
                    } else {
                        // 萬子
                        agari.shuntsu.m[(num % 9) as usize] += 1;

                        if num == 0 || num == 6 {
                            agari.n_yaochu += 1;
                        }
                    }
                }
                _ => {}
            }
        }

        for item in fulo {
            match item.mentsu_type() {
                MentsuType::TYPE_ANKAN => {
                    agari.n_kantsu += 1;
                    agari.n_koutsu += 1;
                    agari.n_ankou += 1;
                    let mut fu = 16;
                    let num = item.pai_list().get(0).pai_num();
                    if num >= 27 {
                        // 字牌
                        fu *= 2;
                        agari.n_zihai += 1;
                        agari.n_yaochu += 1;
                        agari.koutsu.z[(num - 27) as usize] += 1;
                    } else if num >= 18 {
                        // 索子
                        if num == 18 || num == 26 {
                            fu *= 2;
                            agari.n_yaochu += 1;
                        }
                        agari.koutsu.s[(num % 9) as usize] += 1;
                    } else if num >= 9 {
                        // 筒子
                        if num == 9 || num == 17 {
                            fu *= 2;
                            agari.n_yaochu += 1;
                        }
                        agari.koutsu.p[(num % 9) as usize] += 1;
                    } else {
                        // 萬子
                        if num == 0 || num == 8 {
                            fu *= 2;
                            agari.n_yaochu += 1;
                        }

                        agari.koutsu.m[(num % 9) as usize] += 1;
                    }

                    agari.fu += fu;
                }
                MentsuType::TYPE_MINKAN => {
                    agari.n_kantsu += 1;
                    agari.n_koutsu += 1;
                    let mut fu = 8;
                    let num = item.pai_list().get(0).pai_num();
                    if num >= 27 {
                        // 字牌
                        fu *= 2;
                        agari.n_zihai += 1;
                        agari.n_yaochu += 1;
                        agari.koutsu.z[(num - 27) as usize] += 1;
                    } else if num >= 18 {
                        // 索子
                        if num == 18 || num == 26 {
                            fu *= 2;
                            agari.n_yaochu += 1;
                        }
                        agari.koutsu.s[(num % 9) as usize] += 1;
                    } else if num >= 9 {
                        // 筒子
                        if num == 9 || num == 17 {
                            fu *= 2;
                            agari.n_yaochu += 1;
                        }
                        agari.koutsu.p[(num % 9) as usize] += 1;
                    } else {
                        // 萬子
                        if num == 0 || num == 8 {
                            fu *= 2;
                            agari.n_yaochu += 1;
                        }

                        agari.koutsu.m[(num % 9) as usize] += 1;
                    }

                    agari.fu += fu;
                }
                MentsuType::TYPE_KOUTSU => {
                    agari.n_koutsu += 1;
                    let mut fu = 2;
                    let num = item.pai_list().get(0).pai_num();

                    if num >= 27 {
                        // 字牌
                        fu *= 2;
                        agari.n_zihai += 1;
                        agari.n_yaochu += 1;
                        agari.koutsu.z[(num - 27) as usize] += 1;
                    } else if num >= 18 {
                        // 索子
                        if num == 18 || num == 26 {
                            fu *= 2;
                            agari.n_yaochu += 1;
                        }
                        agari.koutsu.s[(num % 9) as usize] += 1;
                    } else if num >= 9 {
                        // 筒子
                        if num == 9 || num == 17 {
                            fu *= 2;
                            agari.n_yaochu += 1;
                        }
                        agari.koutsu.p[(num % 9) as usize] += 1;
                    } else {
                        // 萬子
                        if num == 0 || num == 8 {
                            fu *= 2;
                            agari.n_yaochu += 1;
                        }

                        agari.koutsu.m[(num % 9) as usize] += 1;
                    }

                    agari.fu += fu;
                }
                MentsuType::TYPE_SHUNTSU => {
                    agari.n_shuntsu += 1;
                    let num = item.pai_list().get(0).pai_num();

                    if num >= 18 {
                        // 索子
                        agari.shuntsu.s[(num % 9) as usize] += 1;
                        if num == 18 || num == 24 {
                            agari.n_yaochu += 1;
                        }
                    } else if num >= 9 {
                        // 筒子
                        agari.shuntsu.p[(num % 9) as usize] += 1;
                        if num == 9 || num == 15 {
                            agari.n_yaochu += 1;
                        }
                    } else {
                        // 萬子
                        agari.shuntsu.m[(num % 9) as usize] += 1;

                        if num == 0 || num == 6 {
                            agari.n_yaochu += 1;
                        }
                    }
                }
                _ => {}
            }
        }

        if agari.n_toitsu >= 7 {
            // チートイツ
            agari.fu = 25;
        } else {
            agari.pinfu =
                agari.menzen && agari.fu == 20 && (!agari.tsumo || !self.rule.disable_pinfu_tsumo);

            if agari.tsumo {
                if !agari.pinfu {
                    agari.fu += 2;
                }
            } else if agari.menzen {
                agari.fu += 10;
            } else if agari.fu == 20 {
                agari.fu = 30;
            }

            agari.fu = (agari.fu + 9) / 10 * 10;
        }

        agari
    }

    fn get_condition_yaku(&self, who: usize, state: &AgariState) -> Vec<(String, i32)> {
        let check_list = [is_riichi, is_ippatsu];

        check_list
            .iter()
            .flat_map(|f| f(state, &self.players[who]))
            .collect()
    }

    fn get_dora_yaku(
        &self,
        who: usize,
        mentsu: &[Mentsu],
        fulo: &[Mentsu],
        nukidora: usize,
    ) -> Vec<(String, i32)> {
        let mut ret = Vec::new();
        let dora_pais = self.get_dora();
        let uradora_pais = match self.rule.uradora_type {
            1 => &self.get_uradora()[..self.get_uradora().len().min(1)],
            2.. => self.get_uradora(),
            _ => &[],
        };
        let player = &self.players[who];

        let dora_num = mentsu
            .iter()
            .chain(fulo.iter())
            .flat_map(|m| {
                m.pai_list().iter().take(m.pai_len() as usize).map(|p| {
                    dora_pais
                        .iter()
                        .filter(|d| dora_pai_num(d.pai_num) == p.pai_num())
                        .count()
                })
            })
            .reduce(|acc, e| acc + e)
            .unwrap_or(0)
            + nukidora;
        let uradora_num = match player.is_riichi {
            true => mentsu
                .iter()
                .chain(fulo.iter())
                .flat_map(|m| {
                    m.pai_list().iter().take(m.pai_len() as usize).map(|p| {
                        uradora_pais
                            .iter()
                            .filter(|d| dora_pai_num(d.pai_num) == p.pai_num())
                            .count()
                    })
                })
                .reduce(|acc, e| acc + e)
                .unwrap_or(0),
            false => 0,
        };

        // 面子分解で手牌の個体IDは失われるため、手牌は実牌から数える。
        if self.rule.aka_type != 0 {
            let concealed = player
                .hand()
                .iter()
                .filter(|p| self.rule.is_red(p.pai_num, p.id))
                .count();
            let exposed_and_win = fulo
                .iter()
                .map(|m| (m, true))
                .chain(mentsu.iter().map(|m| (m, false)))
                .map(|(m, open)| {
                    m.pai_list()
                        .iter()
                        .take(m.pai_len() as usize)
                        .filter(|p| {
                            self.rule.is_red(p.pai_num(), p.id())
                                && (p.flag() == MentsuFlag::FLAG_AGARI || open)
                        })
                        .count()
                })
                .sum::<usize>();
            let red = concealed + exposed_and_win;
            if red > 0 {
                ret.push(("赤ドラ".to_string(), red as i32));
            }
        }

        if dora_num > 0 {
            ret.push(("ドラ".to_string(), dora_num as i32));
        }

        if uradora_num > 0 {
            ret.push(("裏ドラ".to_string(), uradora_num as i32));
        }
        ret
    }

    fn get_best_agari(
        &self,
        who: usize,
        mentsu: &[Vec<Mentsu>],
        fulo: &[Mentsu],
        nukidora: usize,
        is_ron: bool,
    ) -> anyhow::Result<Agari> {
        let ret = mentsu
            .iter()
            .map(|m| {
                let agari = self.get_agari(who, m, fulo, is_ron);
                let mut yakus = self.get_condition_yaku(who, &agari);
                yakus.extend(agari.get_yaku_list());

                // Enforce at least one Yaku requirement (excluding Dora)
                if yakus.is_empty() {
                    return Agari::default();
                }

                yakus.extend(self.get_dora_yaku(who, m, fulo, nukidora));
                agari.get_agari(&yakus)
            })
            .max_by_key(|x| x.score);

        if let Some(x) = ret {
            Ok(x)
        } else {
            bail!("Agari tehai or yaku not found")
        }
    }
}

const KAZE_STR: [char; 4] = ['東', '南', '西', '北'];

fn is_menzen_tsumo(state: &AgariState) -> Option<(String, i32)> {
    if state.menzen && state.tsumo {
        Some(("門前清自摸和".to_string(), 1))
    } else {
        None
    }
}

fn is_tanyao(state: &AgariState) -> Option<(String, i32)> {
    if state.n_yaochu == 0 && (state.menzen || state.enable_kuitan) {
        Some(("断么九".to_string(), 1))
    } else {
        None
    }
}

fn is_pinfu(state: &AgariState) -> Option<(String, i32)> {
    if state.pinfu {
        Some(("平和".to_string(), 1))
    } else {
        None
    }
}

fn is_bakaze(state: &AgariState) -> Option<(String, i32)> {
    if state.koutsu.z[state.bakaze as usize] == 1 {
        Some((
            format!("場風 {}", KAZE_STR[state.bakaze as usize]).to_string(),
            1,
        ))
    } else {
        None
    }
}

fn is_zikaze(state: &AgariState) -> Option<(String, i32)> {
    if state.koutsu.z[state.zikaze as usize] == 1 {
        Some((
            format!("自風 {}", KAZE_STR[state.zikaze as usize]).to_string(),
            1,
        ))
    } else {
        None
    }
}

fn is_haku(state: &AgariState) -> Option<(String, i32)> {
    if state.koutsu.z[4] == 1 {
        Some(("役牌 白".to_string(), 1))
    } else {
        None
    }
}

fn is_hatsu(state: &AgariState) -> Option<(String, i32)> {
    if state.koutsu.z[5] == 1 {
        Some(("役牌 發".to_string(), 1))
    } else {
        None
    }
}

fn is_chun(state: &AgariState) -> Option<(String, i32)> {
    if state.koutsu.z[6] == 1 {
        Some(("役牌 中".to_string(), 1))
    } else {
        None
    }
}

fn is_iipeikou(state: &AgariState) -> Option<(String, i32)> {
    if !state.menzen {
        return None;
    }

    let peikou = state
        .shuntsu
        .m
        .iter()
        .chain(state.shuntsu.p.iter())
        .chain(state.shuntsu.s.iter())
        .map(|x| x >> 1)
        .reduce(|acc, e| acc + e);
    if let Some(x) = peikou {
        if x == 1 {
            return Some(("一盃口".to_string(), 1));
        }
    }

    None
}

fn is_sanshoku_doushun(state: &AgariState) -> Option<(String, i32)> {
    for i in 0..7 {
        if state.shuntsu.m[i] > 0 && state.shuntsu.p[i] > 0 && state.shuntsu.s[i] > 0 {
            return Some(("三色同順".to_string(), if state.menzen { 2 } else { 1 }));
        }
    }

    None
}

fn is_ittsu(state: &AgariState) -> Option<(String, i32)> {
    if state.shuntsu.m[0] > 0 && state.shuntsu.m[3] > 0 && state.shuntsu.m[6] > 0 {
        return Some(("一気通貫".to_string(), if state.menzen { 2 } else { 1 }));
    }
    if state.shuntsu.p[0] > 0 && state.shuntsu.p[3] > 0 && state.shuntsu.p[6] > 0 {
        return Some(("一気通貫".to_string(), if state.menzen { 2 } else { 1 }));
    }
    if state.shuntsu.s[0] > 0 && state.shuntsu.s[3] > 0 && state.shuntsu.s[6] > 0 {
        return Some(("一気通貫".to_string(), if state.menzen { 2 } else { 1 }));
    }

    None
}

fn is_chanta(state: &AgariState) -> Option<(String, i32)> {
    if state.n_yaochu >= 5 && state.n_zihai > 0 && state.n_shuntsu > 0 {
        return Some(("混全帯么九".to_string(), if state.menzen { 2 } else { 1 }));
    }

    None
}

fn is_chitoi(state: &AgariState) -> Option<(String, i32)> {
    if state.n_toitsu >= 7 {
        return Some(("七対子".to_string(), 2));
    }

    None
}

fn is_toitoi(state: &AgariState) -> Option<(String, i32)> {
    if state.n_koutsu >= 4 {
        return Some(("対々和".to_string(), 2));
    }

    None
}

fn is_sanankou(state: &AgariState) -> Option<(String, i32)> {
    if state.n_ankou == 3 {
        return Some(("三暗刻".to_string(), 2));
    }

    None
}

fn is_sankantsu(state: &AgariState) -> Option<(String, i32)> {
    if state.n_kantsu == 3 {
        return Some(("三槓子".to_string(), 2));
    }

    None
}

fn is_sanshoku_doukou(state: &AgariState) -> Option<(String, i32)> {
    for i in 0..9 {
        if state.koutsu.m[i] > 0 && state.koutsu.p[i] > 0 && state.koutsu.s[i] > 0 {
            return Some(("三色同刻".to_string(), 2));
        }
    }

    None
}

fn is_honroutou(state: &AgariState) -> Option<(String, i32)> {
    if state.n_shuntsu == 0
        && state.n_zihai > 0
        && ((state.n_yaochu >= 5 && state.n_koutsu == 4)
            || (state.n_yaochu >= 7 && state.n_toitsu >= 7))
    {
        return Some(("混老頭".to_string(), 2));
    }

    None
}

fn is_shosangen(state: &AgariState) -> Option<(String, i32)> {
    if state.koutsu.z[4] + state.koutsu.z[5] + state.koutsu.z[6] == 2
        && state.toitsu.z[4] + state.toitsu.z[5] + state.toitsu.z[6] == 1
    {
        return Some(("小三元".to_string(), 2));
    }

    None
}

fn is_honitsu(state: &AgariState) -> Option<(String, i32)> {
    if state.n_zihai == 0 {
        return None;
    }

    let manzu: i32 = state
        .shuntsu
        .m
        .iter()
        .chain(state.koutsu.m.iter())
        .chain(state.toitsu.m.iter())
        .sum();

    if manzu + state.n_zihai >= 5 {
        return Some(("混一色".to_string(), if state.menzen { 3 } else { 2 }));
    }

    let pinzu: i32 = state
        .shuntsu
        .p
        .iter()
        .chain(state.koutsu.p.iter())
        .chain(state.toitsu.p.iter())
        .sum();

    if pinzu + state.n_zihai >= 5 {
        return Some(("混一色".to_string(), if state.menzen { 3 } else { 2 }));
    }

    let souzu: i32 = state
        .shuntsu
        .s
        .iter()
        .chain(state.koutsu.s.iter())
        .chain(state.toitsu.s.iter())
        .sum();

    if souzu + state.n_zihai >= 5 {
        return Some(("混一色".to_string(), if state.menzen { 3 } else { 2 }));
    }

    None
}

fn is_junchan(state: &AgariState) -> Option<(String, i32)> {
    if state.n_yaochu >= 5 && state.n_shuntsu > 0 && state.n_zihai == 0 {
        return Some(("純全帯么九".to_string(), if state.menzen { 3 } else { 2 }));
    }

    None
}

fn is_ryampeikou(state: &AgariState) -> Option<(String, i32)> {
    if !state.menzen {
        return None;
    }

    let peikou = state
        .shuntsu
        .m
        .iter()
        .chain(state.shuntsu.p.iter())
        .chain(state.shuntsu.s.iter())
        .map(|x| x >> 1)
        .reduce(|acc, e| acc + e);
    if let Some(x) = peikou {
        if x == 2 {
            return Some(("二盃口".to_string(), 3));
        }
    }
    None
}

fn is_chinitsu(state: &AgariState) -> Option<(String, i32)> {
    if state.n_zihai > 0 {
        return None;
    }

    let manzu: i32 = state
        .shuntsu
        .m
        .iter()
        .chain(state.koutsu.m.iter())
        .chain(state.toitsu.m.iter())
        .sum();

    if manzu >= 5 {
        return Some(("清一色".to_string(), if state.menzen { 6 } else { 5 }));
    }

    let pinzu: i32 = state
        .shuntsu
        .p
        .iter()
        .chain(state.koutsu.p.iter())
        .chain(state.toitsu.p.iter())
        .sum();

    if pinzu >= 5 {
        return Some(("清一色".to_string(), if state.menzen { 6 } else { 5 }));
    }

    let souzu: i32 = state
        .shuntsu
        .s
        .iter()
        .chain(state.koutsu.s.iter())
        .chain(state.toitsu.s.iter())
        .sum();

    if souzu >= 5 {
        return Some(("清一色".to_string(), if state.menzen { 6 } else { 5 }));
    }

    None
}

fn is_kokushi(state: &AgariState) -> Option<(String, i32)> {
    if state.kokushi {
        if state.tanki {
            return Some(("国士無双１３面".to_string(), -2));
        } else {
            return Some(("国士無双".to_string(), -1));
        }
    }

    None
}

fn is_suanko(state: &AgariState) -> Option<(String, i32)> {
    if state.n_ankou >= 4 {
        if state.tanki {
            return Some(("四暗刻単騎".to_string(), -2));
        } else {
            return Some(("四暗刻".to_string(), -1));
        }
    }

    None
}

fn is_daisangen(state: &AgariState) -> Option<(String, i32)> {
    if state.koutsu.z[4] + state.koutsu.z[5] + state.koutsu.z[6] == 3 {
        return Some(("大三元".to_string(), -1));
    }

    None
}

fn is_sushiho(state: &AgariState) -> Option<(String, i32)> {
    if state.koutsu.z[0] + state.koutsu.z[1] + state.koutsu.z[2] + state.koutsu.z[3] == 4 {
        return Some(("大四喜".to_string(), -2));
    }

    if state.koutsu.z[0]
        + state.koutsu.z[1]
        + state.koutsu.z[2]
        + state.koutsu.z[3]
        + state.toitsu.z[0]
        + state.toitsu.z[1]
        + state.toitsu.z[2]
        + state.toitsu.z[3]
        >= 4
    {
        return Some(("小四喜".to_string(), -1));
    }

    None
}

fn is_tsuiso(state: &AgariState) -> Option<(String, i32)> {
    let z_toitsu: i32 = state.toitsu.z.iter().sum();
    if z_toitsu >= 7 {
        return Some(("字一色".to_string(), -1));
    }

    let zihai: i32 = state.koutsu.z.iter().chain(state.toitsu.z.iter()).sum();

    if zihai >= 5 {
        return Some(("字一色".to_string(), -1));
    }

    None
}

fn is_ryuiso(state: &AgariState) -> Option<(String, i32)> {
    let n_atama = state.toitsu.s[1]
        + state.toitsu.s[2]
        + state.toitsu.s[3]
        + state.toitsu.s[5]
        + state.toitsu.s[7]
        + state.toitsu.z[5];
    let n_shuntsu = state.shuntsu.s[1];
    let n_koutsu = state.koutsu.s[1]
        + state.koutsu.s[2]
        + state.koutsu.s[3]
        + state.koutsu.s[5]
        + state.koutsu.s[7]
        + state.koutsu.z[5];
    if n_atama > 0 && n_shuntsu + n_koutsu >= 4 {
        return Some(("緑一色".to_string(), -1));
    }

    None
}

fn is_chinroto(state: &AgariState) -> Option<(String, i32)> {
    let n_koutsu = state.koutsu.m[0]
        + state.koutsu.m[8]
        + state.koutsu.p[0]
        + state.koutsu.p[8]
        + state.koutsu.s[0]
        + state.koutsu.s[8];
    let n_atama = state.toitsu.m[0]
        + state.toitsu.m[8]
        + state.toitsu.p[0]
        + state.toitsu.p[8]
        + state.toitsu.s[0]
        + state.toitsu.s[8];
    if n_atama > 0 && n_koutsu >= 4 {
        return Some(("清老頭".to_string(), -1));
    }

    None
}

fn is_sukantsu(state: &AgariState) -> Option<(String, i32)> {
    if state.n_kantsu == 4 {
        return Some(("四槓子".to_string(), -1));
    }

    None
}

fn is_churen(state: &AgariState) -> Option<(String, i32)> {
    if state.churen {
        return Some(("九蓮宝燈".to_string(), -1));
    }

    None
}

impl AgariState {
    ///　あがり役を判定します
    pub fn get_yaku_list(&self) -> Vec<(String, i32)> {
        let check_list = [
            is_menzen_tsumo,
            is_tanyao,
            is_pinfu,
            is_iipeikou,
            is_sanshoku_doushun,
            is_ittsu,
            is_chanta,
            is_chitoi,
            is_toitoi,
            is_sanankou,
            is_sankantsu,
            is_sanshoku_doukou,
            is_honroutou,
            is_shosangen,
            is_honitsu,
            is_junchan,
            is_ryampeikou,
            is_chinitsu,
            is_kokushi,
            is_suanko,
            is_daisangen,
            is_sushiho,
            is_tsuiso,
            is_ryuiso,
            is_chinroto,
            is_sukantsu,
            is_churen,
        ];

        let mut yaku: Vec<_> = check_list.iter().filter_map(|f| f(self)).collect();
        if !self.restrict_yakuhai || !yaku.is_empty() {
            let honors = [is_bakaze, is_zikaze, is_haku, is_hatsu, is_chun];
            yaku.extend(honors.iter().filter_map(|f| f(self)));
        }
        yaku
    }

    /// 上がり点を計算します
    pub fn get_agari(&self, yaku: &[(String, i32)]) -> Agari {
        let mut agari = Agari::default();

        let required = if self.two_han { 2 } else { 1 };
        let base_han: i32 = yaku
            .iter()
            .filter(|(name, _)| !matches!(name.as_str(), "ドラ" | "裏ドラ" | "赤ドラ"))
            .map(|(_, han)| *han)
            .sum();
        if base_han < required && !yaku.iter().any(|(_, han)| *han < 0) {
            return agari;
        }

        let han = yaku.iter().map(|x| x.1).sum::<i32>();
        let yakumans = yaku.iter().filter(|x| x.1 < 0).map(|x| x.1).sum::<i32>();

        if yakumans < 0 {
            // 役満の場合
            agari.fu = 0;
            agari.han = -yakumans * 13;
            agari.score = 32000 * -yakumans;
            agari.yaku = yaku.iter().filter(|x| x.1 < 0).cloned().collect();
        } else {
            agari.fu = self.fu;
            agari.han = han;
            agari.yaku = yaku.to_vec();

            agari.score = if han >= 13 {
                32000
            } else if han >= 11 {
                24000
            } else if han >= 8 {
                16000
            } else if han >= 6 {
                12000
            } else if self.kiriage && matches!((han, self.fu), (4, 30) | (3, 60)) {
                8000
            } else {
                let base = (((agari.fu << (4 + han)) + 99) / 100) * 100;
                8000.min(base)
            };
        }

        agari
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

    #[test]
    fn pinfu_tsumo_and_rule_roundtrip() {
        let mut game = GameStateT {
            rule: RuleT::standard(),
            ..Default::default()
        };
        let hand = [0, 11, 19, 14].map(|n| group(MentsuType::TYPE_SHUNTSU, n));
        let mut hand = hand.to_vec();
        hand.push(group(MentsuType::TYPE_ATAMA, 6));
        assert_eq!(game.get_agari(0, &hand, &[], false).fu, 20);
        game.rule.disable_pinfu_tsumo = true;
        game.rule = game.rule.pack().unpack();
        let tsumo = game.get_agari(0, &hand, &[], false);
        assert!(!tsumo.pinfu);
        assert_eq!(tsumo.fu, 30);
        assert!(game.get_agari(0, &hand, &[], true).pinfu);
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
        assert!(is_tanyao(&game.get_agari(0, &hand, &[pon], true)).is_some());
        game.rule.enable_kuitan = false;
        assert!(game
            .get_agari(0, &hand, &[pon], true)
            .get_yaku_list()
            .is_empty());
        let hand = &hand[..3];
        assert_eq!(
            game.get_agari(0, hand, &[pon, white], true)
                .get_yaku_list()
                .len(),
            1
        );
        game.rule.enable_atozuke = false;
        assert!(game
            .get_agari(0, hand, &[pon, white], true)
            .get_yaku_list()
            .is_empty());
        assert_eq!(
            game.get_agari(0, hand, &[white, pon], true)
                .get_yaku_list()
                .len(),
            1
        );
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
        let agari = game.get_agari(1, &hand, &[chi], false);
        assert!(
            agari.get_yaku_list().is_empty(),
            "{:?}",
            agari.get_yaku_list()
        );
        assert_eq!(agari.n_yaochu, 4);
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
        let closed_yaku = game.get_agari(0, &junchan_hand, &[], true).get_yaku_list();
        assert!(
            closed_yaku.contains(&("純全帯么九".to_string(), 3)),
            "expected 純全帯么九 3 han, got {closed_yaku:?}"
        );
        let open_yaku = game
            .get_agari(0, &junchan_hand[1..], &[junchan_hand[0]], true)
            .get_yaku_list();
        assert!(
            open_yaku.contains(&("純全帯么九".to_string(), 2)),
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
        let chanta_closed = game.get_agari(0, &chanta_hand, &[], true).get_yaku_list();
        assert!(
            chanta_closed.contains(&("混全帯么九".to_string(), 2)),
            "expected 混全帯么九 2 han, got {chanta_closed:?}"
        );
        let chanta_open = game
            .get_agari(0, &chanta_hand[1..], &[chanta_hand[0]], true)
            .get_yaku_list();
        assert!(
            chanta_open.contains(&("混全帯么九".to_string(), 1)),
            "expected 混全帯么九 1 han, got {chanta_open:?}"
        );
    }
}
