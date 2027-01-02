use super::*;
fn test_discard(
    s: &mut GameStateT,
    log: &mut PlayLog,
    history: &mut History,
) -> Result<(PaiT, Vec<usize>)> {
    let mut r = RoundState {
        history: std::mem::take(history),
        ..Default::default()
    };
    let mut players = [Ai::Baseline; 4].map(Ai::create);
    let riichi = View::new(s, &r.history, 0).can_riichi(13);
    let result = r.discard(s, log, &mut players, 13, riichi, &mut Stats::default());
    *history = r.history;
    result
}
#[test]
fn solo_limit() {
    let mut s = GameStateT::default();
    let mut log = PlayLog::new();
    s.create(b"test", 1, &mut log);
    s.load(&wall(7, 0, 0, 0));
    s.start(&mut log);
    let mut stats = Stats::default();
    round(
        &mut s,
        &mut log,
        &mut [Ai::Baseline.create()],
        7,
        &mut stats,
    )
    .unwrap();
    assert_eq!(s.players[0].cursol - 27, 18);
    assert_eq!(stats.draws, 1);
}

#[test]
fn ron_on_declaration_does_not_pay_deposit() {
    let mut s = GameStateT::default();
    let mut log = PlayLog::new();
    s.create(b"test", 4, &mut log);
    for p in s.players.iter_mut().take(2) {
        p.tehai_len = 13;
        for (t, n) in p
            .tehai
            .iter_mut()
            .zip([0, 1, 2, 6, 6, 11, 12, 13, 14, 15, 19, 20, 21])
        {
            t.pai_num = n;
        }
    }
    s.is_non_duplicate = true;
    s.players[0].is_tsumo = true;
    s.players[0].tsumohai.pai_num = 16;
    s.rule.furiten_riichi_type = 1;
    assert!(s.validate_riichi(13).is_ok());
    let mut history = Default::default();
    let (_, claims) = test_discard(&mut s, &mut log, &mut history).unwrap();
    assert_eq!(claims, vec![1]);
    assert_eq!(s.players[0].score, 25000);
    assert_eq!(s.riichibou, 0);
    assert!(!s.players[0].is_riichi);
}
#[test]
fn long_river_preserves_furiten() {
    let mut s = GameStateT::default();
    let mut log = PlayLog::new();
    s.create(b"test", 4, &mut log);
    s.load(&(0..136).collect::<Vec<_>>());
    s.start(&mut log);
    let p = &mut s.players[0];
    p.kawahai_len = 20;
    p.kawahai[0].pai_num = 16;
    p.is_tsumo = true;
    p.tsumohai.pai_num = 31;
    let mut history = [const { Vec::new() }; 4];
    test_discard(&mut s, &mut log, &mut history).unwrap();
    let p = &mut s.players[0];
    assert_eq!(p.kawahai[19].pai_num, 31);
    assert_eq!(history[0][0].pai_num, 16);
    let view = View::new(&s, &history, 1);
    assert_eq!(view.river(0).count(), 21);
    assert_eq!(view.river(0).next().unwrap().pai_num, 16);
    let p = &mut s.players[0];
    for (t, n) in p
        .tehai
        .iter_mut()
        .zip([0, 1, 2, 6, 6, 11, 12, 13, 14, 15, 19, 20, 21])
    {
        t.pai_num = n;
    }
    let tile = PaiT {
        pai_num: 16,
        ..Default::default()
    };
    assert!(s.check_ron(0, &tile).is_some());
    assert!(s.players[0].furiten_with_extra(&history[0]));
}

struct Script(Reaction);
impl Player for Script {
    fn turn(&mut self, _: &View, _: bool, _: u64) -> Result<Turn> {
        Ok(Turn::Discard {
            index: 99,
            riichi: false,
        })
    }
    fn react(&mut self, _: &View, _: &Offer) -> Result<Reaction> {
        Ok(self.0)
    }
}
fn scripts(answers: [Reaction; 4]) -> [Box<dyn Player>; 4] {
    answers.map(|a| Box::new(Script(a)) as Box<dyn Player>)
}
fn table() -> GameStateT {
    let mut s = GameStateT::default();
    s.create(b"test", 4, &mut PlayLog::new());
    s.is_non_duplicate = true;
    s.players[0].is_tsumo = true;
    s.players[0].tsumohai.pai_num = 4;
    for p in &mut s.players {
        p.tehai_len = 13;
        for (t, n) in p
            .tehai
            .iter_mut()
            .zip([2, 3, 5, 6, 9, 11, 13, 15, 17, 19, 21, 23, 25])
        {
            t.pai_num = n;
        }
    }
    s
}
#[test]
fn choose_chi_by_tiles_and_prioritize_pon() {
    use Reaction::*;
    for lowest in 2..=4 {
        let mut s = table();
        let mut players = scripts([Pass, Chi { lowest }, Pass, Pass]);
        let mut r = RoundState::default();
        r.discard(
            &mut s,
            &mut PlayLog::new(),
            &mut players,
            13,
            false,
            &mut Stats::default(),
        )
        .unwrap();
        assert!(r.called);
        assert_eq!(s.teban, 1);
        assert!(!s.players[1].is_tsumo);
        assert_eq!(s.players[1].mentsu[0].pai_list[0].pai_num, lowest);
    }
    let mut s = table();
    s.players[2].tehai[0].pai_num = 4;
    s.players[2].tehai[1].pai_num = 4;
    let mut players = scripts([Pass, Chi { lowest: 3 }, Pon, Pon]);
    let mut stats = Stats::default();
    RoundState::default()
        .discard(
            &mut s,
            &mut PlayLog::new(),
            &mut players,
            13,
            false,
            &mut stats,
        )
        .unwrap();
    assert_eq!(s.teban, 2);
    assert_eq!(s.players[1].mentsu_len, 0);
    let report = stats.players(&[Ai::Mock; 4], 1);
    assert_eq!(report[3]["rejected_actions"]["pon"], 1);
    assert_eq!(report[1]["rejected_actions"]["chi"], 0);
}
#[test]
fn passing_ron_accepts_deposit_and_blocks_next_ron() {
    use Reaction::*;
    let mut s = table();
    s.rule.furiten_riichi_type = 1;
    for p in s.players.iter_mut().take(2) {
        for (t, n) in p
            .tehai
            .iter_mut()
            .zip([0, 1, 2, 6, 6, 11, 12, 13, 14, 15, 19, 20, 21])
        {
            t.pai_num = n;
        }
    }
    s.players[0].tsumohai.pai_num = 16;
    let mut r = RoundState::default();
    let mut stats = Stats::default();
    let mut log = PlayLog::new();
    r.discard(
        &mut s,
        &mut log,
        &mut scripts([Pass; 4]),
        13,
        true,
        &mut stats,
    )
    .unwrap();
    assert!(r.missed[1]);
    assert_eq!(s.riichibou, 1);
    assert_eq!(s.players[0].score, 24000);
    s.teban = 2;
    s.players[2].is_tsumo = true;
    s.players[2].tsumohai.pai_num = 16;
    let (_, claims) = r
        .discard(
            &mut s,
            &mut log,
            &mut scripts([Pass, Ron, Pass, Pass]),
            13,
            false,
            &mut stats,
        )
        .unwrap();
    assert!(claims.is_empty());
    assert_eq!(
        stats.players(&[Ai::Mock; 4], 1)[1]["rejected_actions"]["ron"],
        1
    );
}
#[test]
fn passing_tsumo_is_temporary_only_without_riichi() {
    for riichi in [false, true] {
        let missed = missed_after_discard(false, riichi, true);
        assert!(missed, "ツモ見送り直後はロン不可: 立直={riichi}");
        assert_eq!(missed_after_discard(missed, riichi, false), riichi);
    }
}

#[test]
fn chi_after_passing_ron_allows_ron_before_next_draw() {
    struct Caller;
    impl Player for Caller {
        fn turn(&mut self, v: &View, _: bool, _: u64) -> Result<Turn> {
            // チー直後に一萬を切る。次の自ツモまで進んだらロンできていない。
            assert!(!v.me().is_tsumo);
            assert_eq!(v.me().tehai[0].pai_num, 0);
            Ok(Turn::Discard {
                index: 0,
                riichi: false,
            })
        }
        fn react(&mut self, _: &View, o: &Offer) -> Result<Reaction> {
            match o.from {
                3 => {
                    assert!(o.ron);
                    Ok(Reaction::Pass)
                }
                0 => Ok(Reaction::Chi { lowest: 1 }),
                2 => {
                    assert!(o.ron, "チー後の八萬でロン可能");
                    Ok(Reaction::Ron)
                }
                _ => unreachable!(),
            }
        }
    }
    struct DrawOnly;
    impl Player for DrawOnly {
        fn turn(&mut self, v: &View, _: bool, _: u64) -> Result<Turn> {
            Ok(Turn::Discard {
                index: v.me().tehai_len as usize,
                riichi: false,
            })
        }
        fn react(&mut self, _: &View, _: &Offer) -> Result<Reaction> {
            Ok(Reaction::Pass)
        }
    }
    let mut s = table();
    let mut log = PlayLog::new();
    // 五萬を見逃し、四萬を二三萬でチー。打一萬後も白の役で五八萬待ち。
    let mut ids: Vec<u32> = (0..136).collect();
    for (i, id) in [16, 12, 28].into_iter().enumerate() {
        ids.swap(66 + i, id);
    }
    s.load(&ids);
    s.start(&mut log);
    s.teban = 3;
    for (t, n) in s.players[1]
        .tehai
        .iter_mut()
        .zip([0, 1, 2, 5, 6, 11, 12, 13, 22, 22, 31, 31, 31])
    {
        t.pai_num = n;
    }
    let mut players: Vec<Box<dyn Player>> = vec![
        Box::new(DrawOnly),
        Box::new(Caller),
        Box::new(DrawOnly),
        Box::new(DrawOnly),
    ];
    let outcome = round(&mut s, &mut log, &mut players, 0, &mut Stats::default()).unwrap();
    assert_eq!(outcome, (false, vec![1]));
}

#[test]
fn invalid_index_does_not_become_tsumogiri() {
    let mut s = table();
    let mut log = PlayLog::new();
    s.load(&wall(7, 0, 0, 0));
    s.start(&mut log);
    let err = round(
        &mut s,
        &mut log,
        &mut scripts([Reaction::Pass; 4]),
        7,
        &mut Stats::default(),
    )
    .unwrap_err();
    assert!(err.to_string().contains("99"));
    assert_eq!(s.players[0].kawahai_len, 0);
}
