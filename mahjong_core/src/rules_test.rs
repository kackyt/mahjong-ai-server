use super::*;
use crate::{
    fast_agari::{best_agari_score_from_counts, AgariContext},
    play_log::PlayLog,
};
use rand::{rngs::StdRng, Rng, SeedableRng};

const PINFU: [u8; 13] = [0, 1, 2, 6, 6, 11, 12, 13, 14, 15, 19, 20, 21];

fn tile(n: u8) -> PaiT {
    PaiT {
        pai_num: n,
        id: 3,
        ..Default::default()
    }
}
fn game() -> GameStateT {
    let mut s = GameStateT::default();
    s.create(b"test", 4, &mut PlayLog::new());
    s
}
fn hand(s: &mut GameStateT, i: usize, tiles: &[u8]) {
    let p = &mut s.players[i];
    p.tehai_len = tiles.len() as u32;
    for (v, &n) in p.tehai.iter_mut().zip(tiles) {
        *v = tile(n);
    }
}

#[test]
fn custom_rules_survive_start_and_ecs() {
    let mut s = game();
    let mut log = PlayLog::new();
    let mut rule = RuleT::standard();
    rule.initial_score = 30000;
    rule.enable_kuitan = false;
    rule.enable_wareme = true;
    rule.uradora_type = 0;
    s.create_with_rule(b"test", 4, &mut log, rule.clone());
    s.shuffle();
    s.start(&mut log);
    assert_eq!(s.uradora_len, 0);
    s.tsumo(&mut log).unwrap();
    s.sutehai(&mut log, 13, false).unwrap();
    assert!(!s.next_kyoku(&[1], false));
    s.start(&mut log);
    assert_eq!(s.rule, rule);
    assert!(s.players.iter().all(|p| p.score == 30000));
    s.rule.update_to_default();
    assert_eq!(s.rule, RuleT::standard());
}

#[test]
fn kiriage_boundaries() {
    for (fu, han) in [(30, 4), (60, 3)] {
        let mut s = game();
        let score = |s: &GameStateT| {
            AgariContext::from_game_state(s, 0, false).calc_score_from_han_fu(han, fu, 0)
        };
        assert_eq!(score(&s), 7700);
        s.rule.enable_kiriage = true;
        assert_eq!(score(&s), 8000);
    }
}

#[test]
fn two_han_excludes_dora_at_five_honba() {
    let mut s = game();
    hand(&mut s, 1, &PINFU);
    s.rule.enable_ryanhan_shibari = true;
    s.copy_dora(&[tile(5)]);
    s.tsumobou = 4;
    assert_eq!(s.check_ron(1, &tile(16)).unwrap().han, 3);
    s.tsumobou = 5;
    assert!(s.check_ron(1, &tile(16)).is_none());
    s.players[1].is_riichi = true;
    assert_eq!(s.check_ron(1, &tile(16)).unwrap().han, 4);
}

#[test]
fn red_fives_count_physical_tiles_only() {
    let mut s = game();
    hand(&mut s, 1, &PINFU);
    s.players[1].tehai[7].id = 0;
    assert_eq!(s.check_ron(1, &tile(16)).unwrap().han, 1);
    s.rule.aka_type = 1;
    assert_eq!(s.check_ron(1, &tile(16)).unwrap().han, 2);
    s.players[1].tehai[7].id = 1;
    assert_eq!(s.check_ron(1, &tile(16)).unwrap().han, 1);
    s.rule.aka_type = 2;
    assert_eq!(s.check_ron(1, &tile(16)).unwrap().han, 2);
}

#[test]
fn kan_ura_requires_riichi_and_mode_two() {
    let mut s = game();
    hand(&mut s, 1, &PINFU);
    s.copy_uradora(&[tile(5), tile(5)]);
    assert_eq!(s.check_ron(1, &tile(16)).unwrap().han, 1);
    s.players[1].is_riichi = true;
    for (mode, han) in [(0, 2), (1, 4), (2, 6)] {
        s.rule.uradora_type = mode;
        assert_eq!(s.check_ron(1, &tile(16)).unwrap().han, han);
    }
    s.dora_len = 1;
    s.uradora_len = 1;
    s.reveal_kan_dora();
    assert_eq!(s.uradora_len, 2);
}

#[test]
fn riichi_checks_points_furiten_and_deposits_once() {
    let mut s = game();
    let mut log = PlayLog::new();
    hand(&mut s, 0, &PINFU);
    s.players[0].is_tsumo = true;
    s.players[0].tsumohai = tile(16);
    s.players[0].score = 900;
    s.rule.enable_minus_riichi = false;
    s.rule.furiten_riichi_type = 1;
    assert!(s.sutehai(&mut log, 13, true).is_err());
    s.rule.enable_minus_riichi = true;
    s.rule.furiten_riichi_type = 0;
    assert!(s.sutehai(&mut log, 13, true).is_err());
    assert_eq!(s.riichibou, 0);
    s.rule.furiten_riichi_type = 1;
    s.sutehai(&mut log, 13, true).unwrap();
    assert_eq!((s.riichibou, s.players[0].score), (1, -100));
    assert!(s.check_ron(0, &tile(13)).is_none());
}

#[test]
fn riichi_kan_must_preserve_waits() {
    let mut s = game();
    hand(&mut s, 0, &[0, 0, 0, 6, 6, 11, 12, 13, 14, 15, 19, 20, 21]);
    s.players[0].is_tsumo = true;
    s.players[0].tsumohai = tile(0);
    s.players[0].is_riichi = true;
    assert_eq!(s.check_ankan(0).len(), 1);
    s.rule.kan_in_riichi = 0;
    assert!(s.check_ankan(0).is_empty());
    s.rule.kan_in_riichi = 1;
    hand(&mut s, 0, &[0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 27, 27]);
    assert!(s.check_ankan(0).is_empty());
}

#[test]
fn kuikae_blocks_same_and_suji_discard() {
    let mut s = game();
    let mut log = PlayLog::new();
    hand(&mut s, 0, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13]);
    let m = s.check_chii(0, &tile(0)).pop().unwrap();
    s.operate_fulo(&mut log, 0, m).unwrap();
    s.rule.enable_kuinaoshi = false;
    assert!(s.sutehai(&mut log, 0, false).is_err());
    assert!(s.sutehai(&mut log, 1, false).is_err());
    s.rule.enable_kuinaoshi = true;
    assert_eq!(s.sutehai(&mut log, 1, false).unwrap().pai_num, 3);
}

#[test]
fn draw_keiten_and_dealer_repeat() {
    let mut s = game();
    hand(&mut s, 0, &[0, 1, 2, 6, 6, 11, 12, 13, 14, 16, 19, 20, 21]);
    s.rule.enable_keiten = false;
    assert!(s.tenpai_players().is_empty());
    s.rule.enable_keiten = true;
    let ready = s.nagare(&mut PlayLog::new());
    assert_eq!(ready, vec![0]);
    assert_eq!(
        s.players.each_ref().map(|p| p.score),
        [28000, 24000, 24000, 24000]
    );
    assert!(!s.next_kyoku(&ready, true));
    assert_eq!((s.oya, s.tsumobou), (0, 1));
    s.rule.oyanagare_type = 0;
    assert!(!s.next_kyoku(&[], true));
    assert_eq!(s.oya, 0);
    s.rule.oyanagare_type = 15;
    assert!(!s.next_kyoku(&[], true));
    assert_eq!((s.oya, s.tsumobou), (1, 3));
}

#[test]
fn tobi_and_agariyame() {
    let mut s = game();
    s.players[2].score = -100;
    assert!(s.next_kyoku(&[0], false));
    s.rule.enable_tobi = false;
    assert!(!s.next_kyoku(&[0], false));
    s.oya = 3;
    s.bakaze = 1;
    s.players[3].score = 40000;
    assert!(!s.next_kyoku(&[3], false));
    s.rule.enable_agariyame = true;
    assert!(s.next_kyoku(&[3], false));
}

#[test]
fn wind_extensions_and_target() {
    let mut s = game();
    s.oya = 3;
    s.rule.nannyu_score = 0;
    assert!(s.next_kyoku(&[0], false));
    s.rule.nannyu_score = -1;
    assert!(!s.next_kyoku(&[0], false));
    assert_eq!(s.bakaze, 1);
    s.oya = 3;
    assert!(s.next_kyoku(&[0], false));
    s.rule.shanyu_score = 30000;
    assert!(!s.next_kyoku(&[0], false));
    assert_eq!(s.bakaze, 2);
    s.players[1].score = 30000;
    assert!(s.next_kyoku(&[1], false));
}

#[test]
fn ron_priority_and_deposits() {
    for mode in [0, 1] {
        let mut s = game();
        s.rule.double_ron_type = mode;
        s.riichibou = 1;
        hand(&mut s, 1, &PINFU);
        hand(&mut s, 2, &PINFU);
        let results = s
            .ron_claims(&mut PlayLog::new(), 0, &tile(16), &[2, 1])
            .unwrap();
        assert_eq!(results.len(), 1 + mode as usize);
        assert_eq!(s.players[1].score, 27000);
        assert_eq!(s.players[2].score, 25000 + 1000 * mode as i32);
        assert_eq!(s.riichibou, 0);
        assert_eq!(s.players.iter().map(|p| p.score).sum::<i32>(), 101000);
    }
}

#[test]
fn pao_and_wareme_conserve_points() {
    let mut s = game();
    let p = &mut s.players[1];
    p.mentsu_len = 3;
    for (i, m) in p.mentsu.iter_mut().take(3).enumerate() {
        m.mentsu_type = MentsuType::TYPE_KOUTSU;
        m.pai_len = 3;
        m.pai_list[0].pai_num = 31 + i as u8;
        m.pai_list[2].flag = MentsuFlag::FLAG_TOIMEN;
    }
    let a = Agari {
        score: 32000,
        yaku: vec![("大三元".into(), -1)],
        ..Default::default()
    };
    assert_eq!(s.settle(1, Some(2), &a), [0, 32000, -32000, 0].map(Some));
    s.rule.enable_pao = true;
    assert_eq!(
        s.settle(1, Some(2), &a),
        [0, 32000, -16000, -16000].map(Some)
    );
    assert_eq!(s.settle(1, None, &a), [0, 32000, 0, -32000].map(Some));
    s.rule.enable_wareme = true;
    s.game_id = [3; 16];
    assert_eq!(
        s.settle(1, Some(2), &a),
        [0, 48000, -16000, -32000].map(Some)
    );
    assert_eq!(s.players.iter().map(|p| p.score).sum::<i32>(), 100000);
}

#[test]
fn glass_tiles_leave_one_hidden() {
    let mut rule = RuleT::standard();
    let mut p = tile(4);
    p.id = 0;
    assert!(!rule.is_glass(&p));
    rule.enable_glass_pai = true;
    assert!(rule.is_glass(&p));
    p.id = 3;
    assert!(!rule.is_glass(&p));
}

#[test]
fn pao_is_applied_through_ron_agari() {
    let mut s = game();
    s.rule.enable_pao = true;
    hand(&mut s, 1, &[0, 1, 6, 6]);
    let p = &mut s.players[1];
    p.mentsu_len = 3;
    for (i, m) in p.mentsu[..3].iter_mut().enumerate() {
        m.mentsu_type = MentsuType::TYPE_KOUTSU;
        m.pai_len = 3;
        for t in &mut m.pai_list[..3] {
            t.pai_num = 31 + i as u8;
        }
        m.pai_list[2].flag = MentsuFlag::FLAG_TOIMEN;
    }
    let a = s.ron_agari(&mut PlayLog::new(), 1, 2, &tile(2)).unwrap();
    assert_eq!(a.score, 32000);
    assert_eq!(
        s.players.each_ref().map(|p| p.score),
        [25000, 57000, 9000, 9000]
    );
}

#[test]
fn wareme_tsumo_doubles_only_the_designated_payment() {
    let mut s = game();
    s.game_id = [2; 16];
    s.rule.enable_wareme = true;
    s.teban = 1;
    s.tsumobou = 1;
    hand(&mut s, 1, &PINFU);
    s.players[1].is_tsumo = true;
    s.players[1].tsumohai = tile(16);
    s.tsumo_agari(&mut PlayLog::new()).unwrap();
    assert_eq!(
        s.players.each_ref().map(|p| p.score),
        [24200, 27200, 24100, 24500]
    );
}

#[test]
fn fifth_copy_after_pon_does_not_earn_tenpai_or_dealer_repeat() {
    let mut s = game();
    // 一萬をポンし、手牌は一萬単騎の形。五枚目の一萬は存在しない。
    hand(&mut s, 0, &[0, 10, 11, 12, 13, 14, 15, 24, 25, 26]);
    let p = &mut s.players[0];
    p.mentsu_len = 1;
    let pon = &mut p.mentsu[0];
    pon.mentsu_type = MentsuType::TYPE_KOUTSU;
    pon.pai_len = 3;
    for (id, tile) in pon.pai_list[..3].iter_mut().enumerate() {
        tile.pai_num = 0;
        tile.id = id as u8;
    }
    hand(&mut s, 1, &PINFU);
    let ready = s.nagare(&mut PlayLog::new());
    assert_eq!(ready, vec![1]);
    assert_eq!(s.players[0].score, 24000);
    assert!(!s.next_kyoku(&ready, true));
    assert_eq!(s.oya, 1);
}

#[test]
fn kan_excludes_only_the_exhausted_side_of_a_wait() {
    let mut s = game();
    // 23m の両面待ち。暗槓済みの一萬だけが無効になる。
    hand(&mut s, 0, &[1, 2, 6, 6, 11, 12, 13, 19, 20, 21]);
    let p = &mut s.players[0];
    p.mentsu_len = 1;
    let kan = &mut p.mentsu[0];
    kan.mentsu_type = MentsuType::TYPE_ANKAN;
    kan.pai_len = 4;
    for (id, tile) in kan.pai_list.iter_mut().enumerate() {
        tile.pai_num = 0;
        tile.id = id as u8;
    }
    assert_eq!(waits(p.hand(), p.calls()), vec![3]);
}

#[test]
fn riichi_kan_cannot_use_up_a_winning_tile() {
    let mut s = game();
    hand(&mut s, 0, &[0, 0, 0, 1, 2, 6, 6, 11, 12, 13, 19, 20, 21]);
    let p = &mut s.players[0];
    p.is_tsumo = true;
    p.tsumohai = tile(0);
    // 11m + 123m と分けると七萬も待ちになる。
    assert_eq!(waits(p.hand(), p.calls()), vec![0, 3, 6]);
    assert_eq!(s.check_ankan(0).len(), 1);
    s.players[0].is_riichi = true;
    assert!(s.check_ankan(0).is_empty());
}

#[test]
fn shanten_ignores_tiles_left_behind_by_calls() {
    let mut s = game();
    let mut log = PlayLog::new();
    hand(
        &mut s,
        0,
        &[0, 1, 2, 10, 13, 16, 20, 22, 22, 24, 24, 26, 26],
    );

    // 3回ポンして、そのたびに余り牌を1枚切る
    for (called, discard) in [(22, 10), (24, 13), (26, 16)] {
        s.teban = 2;
        let meld = s.check_pon(0, &tile(called)).remove(0);
        s.operate_fulo(&mut log, 0, meld).unwrap();
        let index = s.players[0]
            .hand()
            .iter()
            .position(|p| p.pai_num == discard)
            .unwrap();
        s.sutehai(&mut log, index, false).unwrap();
    }

    // 残りは123萬と3索単騎の聴牌
    assert_eq!(s.players[0].shanten(), 0);
}

#[test]
fn duplicate_refills_from_dead_wall_without_crossing_seats() {
    let mut s = game();
    let mut log = PlayLog::new();
    s.load(&(0..136).collect::<Vec<_>>());
    s.start(&mut log);
    assert_eq!(s.remain(), 70);
    let mut used = std::collections::BTreeSet::from([0, 5, 10, 11, 12, 13]);
    for p in &s.players {
        for t in p.hand() {
            assert!(used.insert(t.get_pai_id()));
        }
    }
    for (i, n) in [19, 18, 15, 18].into_iter().enumerate() {
        for j in 0..n {
            s.teban = i as u32;
            s.tsumo(&mut log).unwrap();
            let id = s.players[i].tsumohai.get_pai_id();
            assert!(used.insert(id), "重複 {id}");
            if j == 0 {
                assert_eq!(id, [27, 58, 88, 118][i]);
            }
            if j >= [18, 17, 17, 18][i] {
                assert!(id < 10);
            }
            s.sutehai(&mut log, 13, false).unwrap();
        }
    }
    assert_eq!(s.remain(), 0);
    assert_eq!(
        s.evaluate_post_draw_status(),
        crate::game_process::PostDrawAction::Ryuukyoku
    );
}

#[test]
fn calls_preserve_duplicate_draws() {
    for who in [1, 2] {
        let mut s = game();
        let mut log = PlayLog::new();
        let mut ids: Vec<_> = (0..136).collect();
        ids.swap(27, 0);
        ids.swap(45, 4);
        ids.swap(46, 8);
        ids.swap(75, 1);
        ids.swap(76, 2);
        s.load(&ids);
        s.start(&mut log);
        s.tsumo(&mut log).unwrap();
        let tile = s.sutehai(&mut log, 13, false).unwrap();
        let before = s.remain();
        let meld = if who == 1 {
            s.check_chii(1, &tile)
        } else {
            s.check_pon(2, &tile)
        }
        .remove(0);
        s.operate_fulo(&mut log, who, meld).unwrap();
        s.sutehai(&mut log, 0, false).unwrap();
        assert_eq!(s.remain(), before);
        assert_eq!(s.teban, who as u32 + 1);
        for _ in 0..4 {
            let i = s.teban as usize;
            s.tsumo(&mut log).unwrap();
            assert_eq!(s.players[i].tsumohai.get_pai_id(), [28, 58, 88, 118][i]);
            s.sutehai(&mut log, 13, false).unwrap();
        }
    }
}

fn call(s: &mut GameStateT, i: usize, kind: MentsuType, n: u8) {
    let p = &mut s.players[i];
    let m = &mut p.mentsu[p.mentsu_len as usize];
    m.mentsu_type = kind;
    m.pai_len = match kind {
        MentsuType::TYPE_ANKAN | MentsuType::TYPE_MINKAN => 4,
        _ => 3,
    };
    for v in &mut m.pai_list[..m.pai_len as usize] {
        v.pai_num = n;
        v.id = 3;
    }
    p.mentsu_len += 1;
}

/// 席1の和了を求める。AI用の高速計算でも同じ点数になることを合わせて確かめる。
fn agari_of(s: &mut GameStateT, n: u8, is_ron: bool) -> Option<Agari> {
    let agari = if is_ron {
        s.ron_value(1, &tile(n))
    } else {
        s.teban = 1;
        s.players[1].is_tsumo = true;
        s.players[1].tsumohai = tile(n);
        s.clone().tsumo_agari(&mut PlayLog::new()).ok()
    };
    let mut counts = [0u8; 34];
    counts[n as usize] = 1;
    for p in s.players[1].hand() {
        counts[p.pai_num as usize] += 1;
    }
    let calls = s.players[1].mentsu_len as usize;
    let ctx = AgariContext::from_game_state_actual(s, 1);
    assert_eq!(
        best_agari_score_from_counts(&ctx, &counts, n, calls, !is_ron),
        agari.as_ref().map_or(0, |a| a.score),
        "高速計算と点数が違う: {agari:?}"
    );
    agari
}

fn yaku_names(agari: &Agari) -> Vec<&str> {
    agari.yaku.iter().map(|(name, _)| name.as_str()).collect()
}

#[test]
fn toitoi_counts_kans_as_triplets() {
    for kan in [MentsuType::TYPE_MINKAN, MentsuType::TYPE_ANKAN] {
        let mut s = game();
        // 111索・北単騎に、2筒ポン・4萬の槓・7筒ポン
        hand(&mut s, 1, &[18, 18, 18, 30]);
        call(&mut s, 1, MentsuType::TYPE_KOUTSU, 10);
        call(&mut s, 1, kan, 3);
        call(&mut s, 1, MentsuType::TYPE_KOUTSU, 15);
        let agari = agari_of(&mut s, 30, true).expect("対々和で和了できる");
        assert_eq!(yaku_names(&agari), ["対々和"]);
    }
}

#[test]
fn triplet_completed_by_ron_is_not_concealed() {
    // 777萬・222索・888索・88筒・北北のシャンポン待ち
    let tiles = [6, 6, 6, 19, 19, 19, 25, 25, 25, 16, 16, 30, 30];
    let mut s = game();
    hand(&mut s, 1, &tiles);
    let ron = agari_of(&mut s, 30, true).unwrap();
    assert_eq!(yaku_names(&ron), ["対々和", "三暗刻"]);
    assert_eq!(ron.score, 8000);
    let tsumo = agari_of(&mut s, 30, false).unwrap();
    assert_eq!(yaku_names(&tsumo), ["四暗刻"]);
}

#[test]
fn suuankou_tanki_is_still_valid_by_ron() {
    let mut s = game();
    hand(
        &mut s,
        1,
        &[6, 6, 6, 19, 19, 19, 25, 25, 25, 16, 16, 16, 30],
    );
    let agari = agari_of(&mut s, 30, true).unwrap();
    assert_eq!(yaku_names(&agari), ["四暗刻単騎"]);
}

#[test]
fn triplet_completed_by_ron_scores_as_open_for_fu() {
    let mut s = game();
    // 111萬・345索・678索・33萬・55筒。5筒ロンは 20 + 10 + 8 + 2 = 40符
    hand(&mut s, 1, &[0, 0, 0, 2, 2, 13, 13, 20, 21, 22, 23, 24, 25]);
    s.players[1].is_riichi = true;
    let ron = agari_of(&mut s, 13, true).unwrap();
    assert_eq!((ron.han, ron.fu, ron.score), (1, 40, 1300));
}

#[test]
fn honroutou_requires_every_group_to_be_terminal_or_honor() {
    let mut s = game();
    hand(&mut s, 1, &[19, 19, 19, 29]);
    for n in [32, 28, 27] {
        call(&mut s, 1, MentsuType::TYPE_KOUTSU, n);
    }
    // 222索があるので混老頭ではない
    let agari = agari_of(&mut s, 29, true).unwrap();
    assert!(!yaku_names(&agari).contains(&"混老頭"), "{agari:?}");
    assert_eq!(agari.han, 7);

    // 雀頭だけが中張牌の場合も混老頭ではない
    let mut s = game();
    hand(&mut s, 1, &[18, 18, 18, 19]);
    for n in [32, 28, 27] {
        call(&mut s, 1, MentsuType::TYPE_KOUTSU, n);
    }
    let agari = agari_of(&mut s, 19, true).unwrap();
    assert!(!yaku_names(&agari).contains(&"混老頭"), "{agari:?}");
}

#[test]
fn honroutou_accepts_kans() {
    for kind in [MentsuType::TYPE_KOUTSU, MentsuType::TYPE_MINKAN] {
        let mut s = game();
        hand(&mut s, 1, &[18, 18, 18, 29]);
        call(&mut s, 1, kind, 32);
        call(&mut s, 1, MentsuType::TYPE_KOUTSU, 0);
        call(&mut s, 1, MentsuType::TYPE_KOUTSU, 17);
        let agari = agari_of(&mut s, 29, true).unwrap();
        assert_eq!(yaku_names(&agari), ["対々和", "混老頭", "役牌 發"]);
    }
}

#[test]
fn chiitoi_flush_requires_all_seven_pairs() {
    // 筒子6組 + 索子1組: 清一色ではない
    let mut s = game();
    hand(
        &mut s,
        1,
        &[10, 10, 11, 11, 12, 12, 14, 14, 15, 15, 17, 21, 21],
    );
    let agari = agari_of(&mut s, 17, true).unwrap();
    assert_eq!(yaku_names(&agari), ["七対子"]);

    // 萬子4組 + 字牌1組 + 筒子2組: 混一色ではない
    let mut s = game();
    hand(&mut s, 1, &[0, 0, 2, 2, 4, 4, 6, 6, 30, 30, 10, 10, 13]);
    let agari = agari_of(&mut s, 13, true).unwrap();
    assert_eq!(yaku_names(&agari), ["七対子"]);

    // 7組すべてが条件を満たせば付く
    let mut s = game();
    hand(&mut s, 1, &[0, 0, 2, 2, 4, 4, 5, 5, 7, 7, 8, 8, 30]);
    let agari = agari_of(&mut s, 30, true).unwrap();
    assert_eq!(yaku_names(&agari), ["七対子", "混一色"]);
}

#[test]
fn chuuren_is_a_yakuman_in_settlement() {
    let mut s = game();
    hand(&mut s, 1, &[0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 8, 8]);
    for is_ron in [true, false] {
        let agari = agari_of(&mut s, 4, is_ron).unwrap();
        assert_eq!(yaku_names(&agari), ["九蓮宝燈"]);
        assert_eq!((agari.han, agari.score), (13, 32000));
    }
}

/// 面子分解と集計の経路が違う2つの入口で、点数が常に同じになる。
#[test]
fn random_hands_score_the_same_in_both_entry_points() {
    let mut rng = StdRng::seed_from_u64(1);
    let mut wins = 0;
    while wins < 3000 {
        let mut s = game();
        s.bakaze = rng.gen_range(0..2);
        s.oya = [0, 2, 3][rng.gen_range(0..3)];
        s.rule.aka_type = rng.gen_range(0..3);
        s.rule.enable_kuitan = rng.gen();
        s.rule.enable_atozuke = rng.gen();
        s.rule.enable_kiriage = rng.gen();
        s.rule.disable_pinfu_tsumo = rng.gen();
        let dora = [tile(rng.gen_range(0..34)), tile(rng.gen_range(0..34))];
        s.copy_dora(&dora[..1]);
        s.copy_uradora(&dora[1..]);

        // 一色に寄せた手を混ぜ、染め手や役満も通るようにする
        let suit = rng.gen_range(0..6);
        let calls = rng.gen_range(0..4);
        let mut tiles = vec![];
        for i in 0..5 {
            let mut n = rng.gen_range(0..34u8);
            if suit < 3 && n < 27 {
                n = suit * 9 + n % 9;
            }
            if i == 4 {
                tiles.extend([n; 2]);
            } else if i < calls {
                let kinds = [
                    MentsuType::TYPE_KOUTSU,
                    MentsuType::TYPE_MINKAN,
                    MentsuType::TYPE_ANKAN,
                ];
                call(&mut s, 1, kinds[rng.gen_range(0..3)], n);
            } else if n < 27 && n % 9 < 7 && rng.gen_bool(0.7) {
                tiles.extend([n, n + 1, n + 2]);
            } else {
                tiles.extend([n; 3]);
            }
        }
        let mut owned = [0u32; 34];
        for &n in &tiles {
            owned[n as usize] += 1;
        }
        for m in s.players[1].calls() {
            owned[m.pai_list[0].pai_num as usize] += m.pai_len;
        }
        if owned.iter().any(|&n| n > 4) {
            continue;
        }
        let win = tiles.swap_remove(rng.gen_range(0..tiles.len()));
        hand(&mut s, 1, &tiles);
        for p in &mut s.players[1].tehai[..tiles.len()] {
            p.id = rng.gen_range(0..4);
        }
        s.players[1].is_riichi = calls == 0 && rng.gen();
        wins += i32::from(agari_of(&mut s, win, rng.gen()).is_some());
    }
}

#[test]
fn four_wind_pairs_are_not_shousuushii() {
    let mut s = game();
    hand(
        &mut s,
        1,
        &[27, 27, 28, 28, 29, 29, 30, 30, 1, 1, 12, 12, 23],
    );
    let agari = agari_of(&mut s, 23, true).unwrap();
    assert_eq!(yaku_names(&agari), ["七対子"]);
}
