use super::*;

fn game() -> Game {
    let mut g = Game::new(Rules {
        kuitan: true,
        atozuke: true,
        pinfu_tsumo: true,
        players: 4,
    })
    .unwrap();
    let wall: Vec<u32> = (0..136).map(|i| (i * 37) % 136).collect();
    g.state.load(&wall);
    g.state.start(&mut g.log);
    g.draw().unwrap();
    g
}

fn pinfu(g: &mut Game) {
    let p = &mut g.state.players[0];
    for (tile, n) in p
        .tehai
        .iter_mut()
        .zip([0, 1, 2, 6, 6, 11, 12, 13, 14, 15, 19, 20, 21])
    {
        tile.pai_num = n;
    }
    p.tsumohai.pai_num = 33;
}

#[test]
fn invalid_action_is_atomic() {
    let mut g = game();
    let before = g.snapshot();
    assert_eq!(before["scores"], json!(vec![25000; 4]));
    assert_eq!(before["handCounts"], json!([14, 13, 13, 13]));
    assert_eq!(before["remaining"], 69);
    assert!(g.dispatch(Action::Riichi { index: 99 }).is_err());
    assert!(g.dispatch(Action::Pon).is_err());
    assert_eq!(before, g.snapshot());
    pinfu(&mut g);
    g.dispatch(Action::Riichi { index: 13 }).unwrap();
    assert_eq!(g.state.players[0].score, 24000);
    assert_eq!(g.state.riichibou, 1);
}

#[test]
fn reactions_and_pass() {
    for action in [Action::Ron, Action::Pon, Action::Pass] {
        let mut g = game();
        pinfu(&mut g);
        g.state.players[0].is_tsumo = false;
        g.state.teban = 2;
        let ron = matches!(action, Action::Ron);
        let tile = PaiT {
            pai_num: if ron { 16 } else { 6 },
            id: 3,
            ..Default::default()
        };
        g.after_discard(1, tile).unwrap();
        assert_eq!(g.snapshot()["phase"], "reaction");
        let pon = matches!(action, Action::Pon);
        g.dispatch(action).unwrap();
        if ron {
            assert!(g.state.players[0].score > 25000);
            assert!(g.result.is_some());
        } else if pon {
            assert_eq!(g.state.players[0].tehai_len, 11);
            g.dispatch(Action::Ai).unwrap();
            assert_eq!(g.state.players[0].tehai_len, 10);
        } else {
            assert!(g.state.players[2].is_tsumo);
        }
    }
}

#[test]
fn settings_and_match_end() {
    let g = Game::new(Rules {
        kuitan: false,
        atozuke: false,
        pinfu_tsumo: false,
        players: 4,
    })
    .unwrap();
    assert!(
        !g.state.rule.enable_kuitan
            && !g.state.rule.enable_atozuke
            && g.state.rule.disable_pinfu_tsumo
    );
    let mut g = game();
    g.state.taku_cursol = 136;
    g.draw().unwrap();
    assert_eq!(g.snapshot()["phase"], "handEnd");
    g.dispatch(Action::Next).unwrap();
    assert_eq!(g.state.remain(), 69);
    g.state.bakaze = 1;
    g.state.oya = 3;
    g.finish(vec![0], false, "ロン".into());
    assert_eq!(g.snapshot()["phase"], "matchEnd");
    assert!(g.dispatch(Action::Next).is_err());
}

#[test]
fn autoplay_finishes_a_hand() {
    let mut g = game();
    for _ in 0..150 {
        if g.result.is_some() {
            return;
        }
        g.dispatch(Action::Ai).unwrap();
    }
    panic!("自動進行が局内で停止");
}

#[test]
fn furiten_riichi_is_not_offered_or_charged() {
    let mut g = game();
    pinfu(&mut g);
    assert_eq!(g.snapshot()["canRiichi"], true);
    g.state.players[0].kawahai[0].pai_num = 16;
    g.state.players[0].kawahai_len = 1;
    let before = g.snapshot();
    assert!(g.dispatch(Action::Riichi { index: 13 }).is_err());
    assert_eq!(before, g.snapshot());
    assert_eq!(before["canRiichi"], false);
}

#[test]
fn solo_mode_plays_without_opponents() {
    let mut g = Game::new(Rules {
        kuitan: true,
        atozuke: true,
        pinfu_tsumo: true,
        players: 1,
    })
    .unwrap();
    let wall: Vec<u32> = (0..136).map(|i| (i * 37) % 136).collect();
    g.state.load(&wall);
    g.state.start(&mut g.log);
    g.draw().unwrap();

    let snap = g.snapshot();
    assert_eq!(snap["remaining"], 17);
    assert_eq!(snap["scores"].as_array().unwrap().len(), 1);
    assert_eq!(snap["rivers"].as_array().unwrap().len(), 1);
    assert_eq!(snap["melds"].as_array().unwrap().len(), 1);
    assert_eq!(snap["handCounts"].as_array().unwrap().len(), 1);
    assert_eq!(snap["ranks"].as_array().unwrap().len(), 1);
    assert_eq!(snap["rules"]["players"], 1);

    let after = g.dispatch(Action::Discard { index: 0 }).unwrap();
    assert_eq!(after["phase"], "player");
    assert_eq!(after["turn"], 0);

    for _ in 0..150 {
        if g.result.is_some() {
            break;
        }
        g.dispatch(Action::Ai).unwrap();
    }
    assert!(g.result.is_some(), "1人打ちの自動進行が局内で停止");
    let end = g.snapshot();
    assert!(end["rivers"][0].as_array().unwrap().len() <= 18);
    if end["phase"] == "handEnd" {
        let next = g.dispatch(Action::Next).unwrap();
        assert_eq!(next["phase"], "player");
    }
}
