use crate::{player::*, statistics::Stats, strategy::Ai};
use anyhow::{ensure, Context, Result};
use mahjong_core::{
    mahjong_generated::open_mahjong::{GameStateT, MentsuT, PaiT},
    play_log::PlayLog,
};
use rand::{seq::SliceRandom, RngCore, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// 局を識別する値から牌山を生成する。
/// 場風・親・連荘回数をストリームに割り当て、連荘の有無が次の親の山に影響しないようにする。
pub fn wall(seed: u64, wind: u32, dealer: u32, repeat: u32) -> Vec<u32> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    rng.set_stream((wind as u64) << 40 | (dealer as u64) << 32 | repeat as u64);
    let mut ids: Vec<_> = (0..136).collect();
    ids.shuffle(&mut rng);
    ids
}

/// 一人打ちは1局、四人打ちは半荘1回を最後まで進めて集計を返す。
/// `shared` が true なら通常の共有山、false なら席別の個人山を使う。
pub fn play(seed: u64, ais: &[Ai], shared: bool) -> Result<Stats> {
    ensure!(matches!(ais.len(), 1 | 4), "1席または4席を指定してください");
    for ai in ais {
        ai.validate(ais.len() == 1)?;
    }
    let players = ais.iter().map(|ai| ai.create()).collect();
    play_with_players(seed, players, shared).with_context(|| format!("AI={ais:?}"))
}

/// 外部の実装や固定応答の検証用プレイヤーを渡して1試行を実行する。
pub fn play_with_players(
    seed: u64,
    mut players: Vec<Box<dyn Player>>,
    shared: bool,
) -> Result<Stats> {
    ensure!(
        matches!(players.len(), 1 | 4),
        "1席または4席を指定してください"
    );
    let mut s = GameStateT::default();
    let mut log = PlayLog::new();
    s.create(b"simulator", players.len() as u32, &mut log);
    s.is_non_duplicate = shared;
    let mut stats = Stats::default();
    let mut repeat = 0;
    loop {
        let dealer = s.oya;
        let ids = wall(seed, s.bakaze, dealer, repeat);
        s.load(&ids);
        s.start(&mut log);
        if stats.rounds == 0 {
            notify(&mut players, &s, &History::default(), Event::GameStart);
        }
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        // 最上位ビットで牌山と区別し、AIの乱数が山の生成と重ならないようにする。
        rng.set_stream(1 << 63 | (s.bakaze as u64) << 40 | (dealer as u64) << 32 | repeat as u64);
        let (draw, seats) = round(&mut s, &mut log, &mut players, rng.next_u64(), &mut stats)
            .with_context(|| {
                format!(
                    "seed={seed} 局={} 本場={}",
                    s.bakaze * 4 + dealer,
                    s.tsumobou
                )
            })?;
        if players.len() == 1 {
            notify(&mut players, &s, &History::default(), Event::GameEnd);
            break;
        }
        if s.next_kyoku(&seats, draw) {
            stats.finish_game(&s);
            notify(&mut players, &s, &History::default(), Event::GameEnd);
            break;
        }
        repeat = if s.oya == dealer { repeat + 1 } else { 0 };
    }
    Ok(stats)
}

type Players = [Box<dyn Player>];
fn notify(players: &mut Players, s: &GameStateT, h: &History, event: Event) {
    for (i, p) in players.iter_mut().enumerate() {
        p.notify(&View::new(s, h, i), event)
    }
}

#[derive(Default)]
struct RoundState {
    history: History,
    missed: [bool; 4],
    called: bool,
}

/// 自ツモ後もポン・チー後も、打牌時に以前の見逃しを引き継ぐのは立直中だけ。
/// 今回ツモ和了を見送った場合は、立直していなくても新たに同巡フリテンになる。
fn missed_after_discard(previous: bool, riichi: bool, can_tsumo: bool) -> bool {
    can_tsumo || (riichi && previous)
}

fn round(
    s: &mut GameStateT,
    log: &mut PlayLog,
    players: &mut Players,
    seed: u64,
    stats: &mut Stats,
) -> Result<(bool, Vec<usize>)> {
    let solo = players.len() == 1;
    let mut turns = [0i64; 4];
    let mut draw_next = true;
    let mut r = RoundState::default();
    let before = std::array::from_fn::<_, 4, _>(|i| s.players[i].score);
    notify(players, s, &r.history, Event::RoundStart);
    let (draw, seats) = loop {
        let who = s.teban as usize;
        if draw_next {
            if s.remain() == 0 || (solo && turns[0] == 18) {
                break (true, s.nagare(log));
            }
            s.tsumo(log)?;
            turns[who] += 1;
        }
        let can_tsumo = draw_next && s.evaluate_tsumo_agari_score() > 0;
        let view = View::new(s, &r.history, who);
        let action = players[who]
            .turn(&view, can_tsumo, seed.wrapping_add((s.seq as u64) << 16))
            .with_context(|| format!("席={who} 手番"))?;
        let (index, riichi) = match action {
            Turn::Tsumo => {
                ensure!(can_tsumo, "席={who} 不正な応答 {action:?}");
                let tile = s.players[who].tsumohai.clone();
                stats.win(who, s.tsumo_agari(log)?, turns[who]);
                notify(
                    players,
                    s,
                    &r.history,
                    Event::Win {
                        seat: who,
                        from: who,
                        tile: &tile,
                    },
                );
                break (false, vec![who]);
            }
            Turn::Discard { index, riichi } => {
                let p = view.me();
                let len = p.tehai_len as usize;
                ensure!(
                    (index < len && !p.is_riichi) || (index == len && p.is_tsumo),
                    "席={who} 不正な応答 {action:?}"
                );
                r.missed[who] = missed_after_discard(r.missed[who], p.is_riichi, can_tsumo);
                if riichi && !view.can_riichi(index) {
                    stats.reject(who, "riichi");
                    players[who].notify(&view, Event::Rejected("riichi"));
                    (index, false)
                } else {
                    (index, riichi)
                }
            }
        };
        let (tile, claims) = r
            .discard(s, log, players, index, riichi, stats)
            .with_context(|| format!("席={who} 応答={action:?}"))?;
        if !claims.is_empty() {
            let mut winners = Vec::new();
            for (i, a) in s.ron_claims(log, who, &tile, &claims)? {
                stats.win(i, a, turns[i] + 1);
                notify(
                    players,
                    s,
                    &r.history,
                    Event::Win {
                        seat: i,
                        from: who,
                        tile: &tile,
                    },
                );
                winners.push(i);
            }
            stats.record_ron(who, &winners);
            break (false, winners);
        }
        draw_next = !r.called;
    };
    stats.finish_round(s, draw, &seats);
    let delta = std::array::from_fn(|i| s.players[i].score - before[i]);
    notify(players, s, &r.history, Event::RoundEnd { draw, delta });
    Ok((draw, seats))
}

impl RoundState {
    fn discard(
        &mut self,
        s: &mut GameStateT,
        log: &mut PlayLog,
        players: &mut Players,
        index: usize,
        riichi: bool,
        stats: &mut Stats,
    ) -> Result<(PaiT, Vec<usize>)> {
        let who = s.teban as usize;
        let p = &mut s.players[who];
        if p.kawahai_len as usize == p.kawahai.len() {
            self.history[who].push(p.kawahai[0].clone());
            p.kawahai.rotate_left(1);
            p.kawahai_len -= 1;
        }
        // 宣言時だけ仮の河を作る。他家の応答が揃うまでは点棒を動かさない。
        let mut preview;
        let (mut tile, table) = if riichi {
            preview = s.clone();
            (
                preview.sutehai(&mut PlayLog::new(), index, false)?,
                &preview,
            )
        } else {
            (s.sutehai(log, index, false)?, &*s)
        };
        let mut claims = Vec::new();
        let mut call: Option<(usize, MentsuT, Reaction)> = None;
        for d in 1..players.len() {
            let i = (who + d) % players.len();
            let view = View::new(table, &self.history, i);
            let ron = !self.missed[i]
                && table.check_ron(i, &tile).is_some()
                && !view.me().furiten_with_extra(&self.history[i]);
            let (pon, chi) = if table.remain() > 0 {
                (table.check_pon(i, &tile), table.check_chii(i, &tile))
            } else {
                (vec![], vec![])
            };
            let offer = Offer {
                from: who,
                tile: &tile,
                riichi,
                ron,
                pon: &pon,
                chi: &chi,
            };
            let answer = players[i]
                .react(&view, &offer)
                .with_context(|| format!("応答席={i}"))?;
            if ron && answer != Reaction::Ron {
                self.missed[i] = true;
            }
            let (kind, meld) = match answer {
                Reaction::Pass => continue,
                Reaction::Ron if ron => {
                    claims.push(i);
                    continue;
                }
                Reaction::Ron => ("ron", None),
                Reaction::Pon => ("pon", pon.first()),
                Reaction::Chi { lowest } => {
                    ("chi", chi.iter().find(|m| m.pai_list[0].pai_num == lowest))
                }
            };
            if let Some(m) = meld {
                if call.is_none()
                    || matches!(call, Some((_, _, Reaction::Chi { .. }))) && answer == Reaction::Pon
                {
                    call = Some((i, m.clone(), answer));
                }
            } else {
                stats.reject(i, kind);
                players[i].notify(&view, Event::Rejected(kind));
            }
        }
        if riichi {
            tile = s.sutehai(log, index, claims.is_empty())?;
        }
        notify(
            players,
            s,
            &self.history,
            Event::Discard {
                seat: who,
                tile: &tile,
            },
        );
        self.called = false;
        if let Some((seat, meld, _)) = call.filter(|_| claims.is_empty()) {
            s.operate_fulo(log, seat, meld.clone())?;
            notify(
                players,
                s,
                &self.history,
                Event::Call {
                    seat,
                    from: who,
                    meld: &meld,
                },
            );
            self.called = true;
        }
        Ok((tile, claims))
    }
}

#[cfg(test)]
#[path = "round_tests.rs"]
mod tests;
