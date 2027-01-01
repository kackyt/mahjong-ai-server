use mahjong_core::{
    agari::{add_machi_to_mentsu, AgariBehavior},
    fbs_utils::GetTsumo,
    mahjong_generated::open_mahjong::{
        GameStateT, Mentsu, MentsuFlag, MentsuPai, MentsuType, Pai, PaiT,
    },
    shanten::{all_of_mentsu, PaiState},
};
use once_cell::sync::Lazy;
use std::{
    collections::HashMap,
    ffi::{c_char, c_void, CStr},
};

use crate::registry::G_REGISTRY;

use crate::bindings::{
    MJIKawahai, MJITehai, MJITehai1, MJMI_FUKIDASHI, MJMI_GETAGARITEN, MJMI_GETDORA,
    MJMI_GETHAIREMAIN, MJMI_GETKAWA, MJMI_GETKAWAEX, MJMI_GETMACHI, MJMI_GETRULE, MJMI_GETSCORE,
    MJMI_GETTEHAI, MJMI_GETVERSION, MJMI_GETVISIBLEHAIS, MJMI_SETSTRUCTTYPE, MJRL_77MANGAN,
    MJRL_AKA5, MJRL_AKA5S, MJRL_BUTTOBI, MJRL_DBLRONCHONBO, MJRL_DORAPLUS, MJRL_FURITENREACH,
    MJRL_KANINREACH, MJRL_KANSAKI, MJRL_KARATEN, MJRL_KUINAOSHI, MJRL_KUITAN, MJRL_MOCHITEN,
    MJRL_NANNYU, MJRL_NANNYU_SCORE, MJRL_NOTENOYANAGARE, MJRL_PAO, MJRL_PINZUMO, MJRL_RYANSHIBA,
    MJRL_SCORE0REACH, MJRL_SHANYU, MJRL_SHANYU_SCORE, MJRL_TOPOYAAGARIEND, MJRL_URADORA,
    MJRL_WAREME, MJR_NOTCARED,
};

extern crate libc;

// スレッドセーフではない
pub static mut G_STATE: Lazy<GameStateT> = Lazy::new(Default::default);
// G_REGISTRY is defined in registry.rs
pub static mut G_STRUCTURE_TYPE: Lazy<HashMap<*mut c_void, usize>> = Lazy::new(HashMap::new);
pub type MJPInterfaceFuncP = unsafe extern "system" fn(*mut c_void, usize, usize, usize) -> usize;

fn get_rule(state: &GameStateT, idx: u32) -> u32 {
    match idx {
        MJRL_KUITAN => state.rule.enable_kuitan as u32,
        MJRL_KANSAKI => (state.rule.enable_kansaki || !state.rule.enable_atozuke) as u32,
        MJRL_PAO => state.rule.enable_pao as u32,
        MJRL_MOCHITEN => state.rule.initial_score,
        MJRL_BUTTOBI => state.rule.enable_tobi as u32,
        MJRL_WAREME => state.rule.enable_wareme as u32,
        MJRL_AKA5 => {
            if state.rule.aka_type != 0 {
                1
            } else {
                0
            }
        }
        MJRL_AKA5S => state.rule.aka_type,
        MJRL_SHANYU => {
            if state.rule.shanyu_score < 0 {
                1
            } else if state.rule.shanyu_score == 0 {
                0
            } else {
                2
            }
        }
        MJRL_SHANYU_SCORE => state.rule.shanyu_score as u32,
        MJRL_NANNYU => {
            if state.rule.nannyu_score < 0 {
                1
            } else if state.rule.nannyu_score == 0 {
                0
            } else {
                2
            }
        }
        MJRL_NANNYU_SCORE => state.rule.nannyu_score as u32,
        MJRL_KUINAOSHI => state.rule.enable_kuinaoshi as u32,
        MJRL_URADORA => state.rule.uradora_type as u32,
        MJRL_SCORE0REACH => state.rule.enable_minus_riichi as u32,
        MJRL_RYANSHIBA => state.rule.enable_ryanhan_shibari as u32,
        MJRL_DORAPLUS => 0,
        MJRL_FURITENREACH => state.rule.furiten_riichi_type,
        MJRL_KARATEN => state.rule.enable_keiten as u32,
        MJRL_PINZUMO => (!state.rule.disable_pinfu_tsumo) as u32,
        crate::bindings::MJRL_RON => state.rule.double_ron_type,
        MJRL_NOTENOYANAGARE => state.rule.oyanagare_type,
        MJRL_KANINREACH => state.rule.kan_in_riichi,
        MJRL_TOPOYAAGARIEND => state.rule.enable_agariyame as u32,
        MJRL_77MANGAN => state.rule.enable_kiriage as u32,
        MJRL_DBLRONCHONBO => 0,
        _ => MJR_NOTCARED,
    }
}

fn get_snapshot_for_instance(inst_usize: usize) -> Option<GameStateT> {
    let registry = G_REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    registry.get(inst_usize).map(|world| {
        let mut local_state = GameStateT::default();
        world.to_game_state(&mut local_state);
        local_state
    })
}

unsafe fn mjsend_message_impl(
    inst: *mut c_void,
    message: usize,
    param1: usize,
    param2: usize,
    pstate: &mut PaiState,
) -> usize {
    let inst_usize = inst as usize;
    let message_u32 = message as u32;
    let taku_owned = match message_u32 {
        MJMI_FUKIDASHI | MJMI_SETSTRUCTTYPE | MJMI_GETSCORE | MJMI_GETVERSION => None,
        _ => get_snapshot_for_instance(inst_usize),
    };

    let taku: &GameStateT = if let Some(ref s) = taku_owned {
        s
    } else {
        unsafe { &*std::ptr::addr_of!(G_STATE) }
    };

    /*
    println!(
        "message flag = {:08x} param1 = {:08x} param2 = {:08x}",
        message, param1, param2
    );
     */

    match message as u32 {
        MJMI_GETRULE => get_rule(taku, param1 as u32).try_into().unwrap(),
        MJMI_GETTEHAI => {
            let map = unsafe { &*std::ptr::addr_of!(G_STRUCTURE_TYPE) };

            let v = map.get(&inst);

            if let Some(typ) = v {
                if *typ == 1 {
                    let tehai: &mut MJITehai1 =
                        &mut *std::ptr::with_exposed_provenance_mut::<MJITehai1>(param2);

                    if param1 == 0 {
                        let player = &taku.players[taku.teban as usize];

                        for i in 0..player.tehai_len as usize {
                            tehai.tehai[i] = player.tehai[i].pai_num as u32;
                        }
                        tehai.tehai_max = player.tehai_len;
                        tehai.minkan_max = 0;
                        tehai.minkou_max = 0;
                        tehai.minshun_max = 0;
                        tehai.ankan_max = 0;
                    }

                    return 1;
                }
            }
            let tehai: &mut MJITehai =
                &mut *std::ptr::with_exposed_provenance_mut::<MJITehai>(param2);

            if param1 == 0 {
                let player = &taku.players[taku.teban as usize];

                for i in 0..player.tehai_len as usize {
                    tehai.tehai[i] = player.tehai[i].pai_num as u32;
                }
                tehai.tehai_max = player.tehai_len;
                tehai.minkan_max = 0;
                tehai.minkou_max = 0;
                tehai.minshun_max = 0;
                tehai.ankan_max = 0;
            }

            1
        }
        MJMI_GETMACHI => {
            let p: *const MJITehai = std::ptr::with_exposed_provenance::<MJITehai>(param1);
            let mut p2: *mut u32 = std::ptr::with_exposed_provenance_mut::<u32>(param2);

            let mut v_fulo: Vec<Mentsu> = Vec::new();
            let mut num = 0;

            if p.is_null() {
                let player = &taku.players[taku.teban as usize];

                pstate.init(&player.tehai[0..player.tehai_len as usize]);

                v_fulo = player.mentsu[0..player.mentsu_len as usize]
                    .iter()
                    .map(|x| x.pack())
                    .collect();
            } else {
                let mut tehai: Vec<PaiT> = Vec::new();

                for i in 0..(*p).tehai_max as usize {
                    tehai.push(PaiT {
                        pai_num: (*p).tehai[i] as u8,
                        id: 0,
                        is_tsumogiri: false,
                        is_riichi: false,
                        is_nakare: false,
                    });
                }

                pstate.init(&tehai);

                for i in 0..(*p).minkan_max as usize {
                    let n = (*p).minkan[i] as u8;
                    v_fulo.push(Mentsu::new(
                        &[
                            MentsuPai::new(n, 0, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 1, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 2, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 3, MentsuFlag::FLAG_NONE),
                        ],
                        4,
                        MentsuType::TYPE_MINKAN,
                    ));
                }
                for i in 0..(*p).minkou_max as usize {
                    let n = (*p).minkou[i] as u8;
                    v_fulo.push(Mentsu::new(
                        &[
                            MentsuPai::new(n, 0, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 1, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 2, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(0, 0, MentsuFlag::FLAG_NONE),
                        ],
                        4,
                        MentsuType::TYPE_KOUTSU,
                    ));
                }
                for i in 0..(*p).minshun_max as usize {
                    let n = (*p).minshun[i] as u8;
                    v_fulo.push(Mentsu::new(
                        &[
                            MentsuPai::new(n, 0, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n + 1, 0, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n + 2, 0, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(0, 0, MentsuFlag::FLAG_NONE),
                        ],
                        4,
                        MentsuType::TYPE_SHUNTSU,
                    ));
                }
                for i in 0..(*p).ankan_max as usize {
                    let n = (*p).ankan[i] as u8;
                    v_fulo.push(Mentsu::new(
                        &[
                            MentsuPai::new(n, 0, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 1, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 2, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 3, MentsuFlag::FLAG_NONE),
                        ],
                        4,
                        MentsuType::TYPE_ANKAN,
                    ));
                }
            }

            for i in 0..34 {
                if i >= 27 {
                    pstate.hai_count_z[i - 27] += 1;
                } else if i >= 18 {
                    pstate.hai_count_s[i - 18] += 1;
                } else if i >= 9 {
                    pstate.hai_count_p[i - 9] += 1;
                } else {
                    pstate.hai_count_m[i] += 1;
                }
                let mut all_mentsu = all_of_mentsu(pstate, v_fulo.len());
                if v_fulo.is_empty() {
                    all_mentsu.extend(mahjong_core::shanten::all_of_chiitoitsu(pstate));
                }
                if i >= 27 {
                    pstate.hai_count_z[i - 27] -= 1;
                } else if i >= 18 {
                    pstate.hai_count_s[i - 18] -= 1;
                } else if i >= 9 {
                    pstate.hai_count_p[i - 9] -= 1;
                } else {
                    pstate.hai_count_m[i] -= 1;
                }

                if !all_mentsu.is_empty() {
                    *p2 = 1;
                    num += 1;
                } else {
                    *p2 = 0;
                }
                p2 = p2.add(1);
            }

            num
        }
        MJMI_GETAGARITEN => {
            let p: *const MJITehai = std::ptr::with_exposed_provenance::<MJITehai>(param1);
            let agari_pai = Pai::new(param2 as u8, 0, false, false, false);

            let mut v_fulo: Vec<Mentsu> = Vec::new();

            if p.is_null() {
                let player = &taku.players[taku.teban as usize];

                pstate.init(&player.tehai[0..player.tehai_len as usize]);

                v_fulo = player.mentsu[0..player.mentsu_len as usize]
                    .iter()
                    .map(|x| x.pack())
                    .collect();
            } else {
                let mut tehai: Vec<PaiT> = Vec::new();

                for i in 0..(*p).tehai_max as usize {
                    tehai.push(PaiT {
                        pai_num: (*p).tehai[i] as u8,
                        id: 0,
                        is_tsumogiri: false,
                        is_riichi: false,
                        is_nakare: false,
                    });
                }

                pstate.init(&tehai);
                for i in 0..(*p).minkan_max as usize {
                    let n = (*p).minkan[i] as u8;
                    v_fulo.push(Mentsu::new(
                        &[
                            MentsuPai::new(n, 0, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 1, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 2, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 3, MentsuFlag::FLAG_NONE),
                        ],
                        4,
                        MentsuType::TYPE_MINKAN,
                    ));
                }
                for i in 0..(*p).minkou_max as usize {
                    let n = (*p).minkou[i] as u8;
                    v_fulo.push(Mentsu::new(
                        &[
                            MentsuPai::new(n, 0, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 1, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 2, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(0, 0, MentsuFlag::FLAG_NONE),
                        ],
                        4,
                        MentsuType::TYPE_KOUTSU,
                    ));
                }
                for i in 0..(*p).minshun_max as usize {
                    let n = (*p).minshun[i] as u8;
                    v_fulo.push(Mentsu::new(
                        &[
                            MentsuPai::new(n, 0, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n + 1, 0, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n + 2, 0, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(0, 0, MentsuFlag::FLAG_NONE),
                        ],
                        4,
                        MentsuType::TYPE_SHUNTSU,
                    ));
                }
                for i in 0..(*p).ankan_max as usize {
                    let n = (*p).ankan[i] as u8;
                    v_fulo.push(Mentsu::new(
                        &[
                            MentsuPai::new(n, 0, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 1, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 2, MentsuFlag::FLAG_NONE),
                            MentsuPai::new(n, 3, MentsuFlag::FLAG_NONE),
                        ],
                        4,
                        MentsuType::TYPE_ANKAN,
                    ));
                }
            }

            pstate.append(&agari_pai.unpack());

            let mut all_mentsu = all_of_mentsu(pstate, v_fulo.len());
            if v_fulo.is_empty() {
                all_mentsu.extend(mahjong_core::shanten::all_of_chiitoitsu(pstate));
            }
            let all_of_mentsu_with_agari = add_machi_to_mentsu(&all_mentsu, &agari_pai);

            let result = taku.get_best_agari(
                taku.teban as usize,
                &all_of_mentsu_with_agari,
                &v_fulo,
                0,
                true,
            );

            if let Ok(agari) = result {
                agari.score.try_into().unwrap()
            } else {
                0
            }
        }
        MJMI_GETKAWA => {
            let idx = param1 & 0xFFFF;
            let player = &taku.players[idx];
            let mut p: *mut u32 = std::ptr::with_exposed_provenance_mut::<u32>(param2);

            for tile in &player.kawahai[..player.kawahai_len as usize] {
                *p = tile.pai_num as u32;
                p = p.add(1);
            }

            player.kawahai_len.try_into().unwrap()
        }
        MJMI_GETKAWAEX => {
            let idx = param1 & 0xFFFF;
            let player = &taku.players[idx];
            let mut p: *mut MJIKawahai =
                std::ptr::with_exposed_provenance_mut::<MJIKawahai>(param2);

            for tile in &player.kawahai[..player.kawahai_len as usize] {
                let kawa_ref = &mut *p;

                kawa_ref.hai = tile.pai_num as u16;
                kawa_ref.state = 0;
                p = p.add(1);
            }

            player.kawahai_len.try_into().unwrap()
        }
        MJMI_FUKIDASHI => {
            let p_cstr: *const c_char = std::ptr::with_exposed_provenance::<i8>(param1);
            let c_str: &CStr = CStr::from_ptr(p_cstr);
            println!("fukidashi");

            if let Ok(_str_slice) = c_str.to_str() {
                // println!("{}", str_slice);
            }

            0
        }
        MJMI_GETDORA => {
            let mut p: *mut u32 = std::ptr::with_exposed_provenance_mut::<u32>(param1);
            let dora = taku.get_dora();
            for pai in dora {
                *p = pai.pai_num as u32;
                p = p.add(1);
            }
            dora.len()
        }
        MJMI_GETHAIREMAIN => taku.remain().try_into().unwrap(),
        MJMI_GETVISIBLEHAIS => {
            let player = &taku.players[taku.teban as usize];

            player.tehai[0..player.tehai_len as usize]
                .iter()
                .chain(player.kawahai[0..player.kawahai_len as usize].iter())
                .chain(taku.get_dora())
                .chain(player.get_tsumohai().iter())
                .chain(
                    taku.players[..taku.player_len as usize]
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| *i != taku.teban as usize)
                        .flat_map(|(_, p)| p.tehai[..p.tehai_len as usize].iter())
                        .filter(|tile| taku.rule.is_glass(tile)),
                )
                .filter(|x| x.pai_num == param1 as u8)
                .count()
        }
        MJMI_SETSTRUCTTYPE => {
            let map = unsafe { &mut *std::ptr::addr_of_mut!(G_STRUCTURE_TYPE) };
            map.insert(inst, param1);
            0
        }
        MJMI_GETSCORE => 25000,
        MJMI_GETVERSION => 12,
        _ => 0,
    }
}

/// # Safety
///
/// この関数はFIIから呼び出されるため、引数が有効なポインタ・値であることを前提とします。
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub unsafe extern "system" fn mjsend_message(
    inst: *mut c_void,
    message: usize,
    param1: usize,
    param2: usize,
) -> usize {
    use std::mem::MaybeUninit;

    let mut array: [MaybeUninit<u8>; std::mem::size_of::<PaiState>()] =
        MaybeUninit::uninit().assume_init();
    let mut pstate = std::ptr::read(array.as_mut_ptr() as *mut PaiState);
    mjsend_message_impl(inst, message, param1, param2, &mut pstate)
}

/// # Safety
///
/// この関数はFIIから呼び出されるため、引数が有効なポインタ・値であることを前提とします。
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub unsafe fn mjsend_message(
    inst: *mut c_void,
    message: usize,
    param1: usize,
    param2: usize,
) -> usize {
    let mut pstate = PaiState::default();
    mjsend_message_impl(inst, message, param1, param2, &mut pstate)
}

#[cfg(test)]
mod rule_tests {
    use super::*;
    use mahjong_core::mahjong_generated::open_mahjong::RuleT;

    #[test]
    fn reports_current_game_rules() {
        let mut state = GameStateT {
            rule: RuleT::standard(),
            ..Default::default()
        };
        assert_eq!(get_rule(&state, MJRL_PINZUMO), 1);
        assert_eq!(get_rule(&state, MJRL_KANSAKI), 0);
        state.rule.disable_pinfu_tsumo = true;
        state.rule.enable_atozuke = false;
        state.rule.double_ron_type = 1;
        assert_eq!(get_rule(&state, MJRL_PINZUMO), 0);
        assert_eq!(get_rule(&state, MJRL_KANSAKI), 1);
        assert_eq!(get_rule(&state, crate::bindings::MJRL_RON), 1);
    }
}
