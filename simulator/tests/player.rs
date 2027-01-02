//! 外部プレイヤーから見える情報だけで通知順と点数を検証する。
use anyhow::Result;
use simulator::{player::*, simulation::play_with_players, strategy::Ai};
use std::{cell::RefCell, rc::Rc};

struct Observer {
    seat: usize,
    inner: Box<dyn Player>,
    start: [i32; 4],
    events: Rc<RefCell<Vec<String>>>,
    pending: Option<usize>,
}
impl Player for Observer {
    fn turn(&mut self, v: &View, win: bool, seed: u64) -> Result<Turn> {
        assert_eq!(v.seat, self.seat);
        assert!(self.pending.is_none());
        self.inner.turn(v, win, seed)
    }
    fn react(&mut self, v: &View, o: &Offer) -> Result<Reaction> {
        assert_ne!(o.from, self.seat);
        assert_eq!(v.river(o.from).last().unwrap().pai_num, o.tile.pai_num);
        assert!(self.pending.replace(o.from).is_none());
        self.inner.react(v, o)
    }
    fn notify(&mut self, v: &View, e: Event) {
        assert_eq!(v.seat, self.seat);
        match e {
            Event::GameStart => assert_eq!(v.remaining(), 70),
            Event::RoundStart => {
                assert_eq!(v.wind(), (self.seat as u32 + 4 - v.round() % 4) % 4);
                self.start = v.scores();
            }
            Event::Discard { seat, .. } => {
                assert_eq!(self.pending.take(), (seat != self.seat).then_some(seat))
            }
            Event::Call { seat, from, .. } => {
                assert!(!v.melds(seat).is_empty());
                assert!(v.river(from).last().unwrap().is_nakare);
                if seat == self.seat {
                    assert!(!v.me().is_tsumo);
                }
            }
            Event::RoundEnd { delta, .. } => {
                assert_eq!(
                    v.scores(),
                    std::array::from_fn(|i| self.start[i] + delta[i])
                );
                assert!(self.pending.is_none());
            }
            Event::Rejected(kind) => panic!("予期しない却下: {kind}"),
            _ => {}
        }
        self.events.borrow_mut().push(format!("{e:?}"));
        self.inner.notify(v, e);
    }
}

#[test]
fn each_seat_observes_the_same_confirmed_events_once() -> Result<()> {
    let logs: Vec<_> = (0..4).map(|_| Rc::new(RefCell::new(Vec::new()))).collect();
    let players = logs
        .iter()
        .enumerate()
        .map(|(seat, events)| {
            Box::new(Observer {
                seat,
                inner: Ai::Baseline.create(),
                events: events.clone(),
                start: [0; 4],
                pending: None,
            }) as Box<dyn Player>
        })
        .collect();
    let stats = play_with_players(0, players, false)?;
    let first = logs[0].borrow();
    assert_eq!(first.first().unwrap(), "GameStart");
    assert_eq!(first.last().unwrap(), "GameEnd");
    for name in ["RoundStart", "RoundEnd"] {
        assert_eq!(
            first.iter().filter(|s| s.starts_with(name)).count() as i64,
            stats.rounds
        );
    }
    assert!(first.iter().any(|s| s.starts_with("Call")));
    for log in &logs[1..] {
        assert_eq!(*first, *log.borrow());
    }
    Ok(())
}
