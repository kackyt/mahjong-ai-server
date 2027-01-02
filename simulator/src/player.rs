//! 席番号は起家を0とする絶対席。判断要求では履歴を確定せず、通知で確定する。
use crate::strategy::baseline;
use anyhow::Result;
use mahjong_core::{
    mahjong_generated::open_mahjong::{GameStateT, MentsuT, PaiT, PlayerT},
    play_log::PlayLog,
};

pub type History = [Vec<PaiT>; 4];

/// 他家の手牌や未公開の山にアクセスできない読み取り専用の局面。
pub struct View<'a> {
    state: &'a GameStateT,
    history: &'a History,
    pub seat: usize,
}
impl<'a> View<'a> {
    pub(crate) fn new(state: &'a GameStateT, history: &'a History, seat: usize) -> Self {
        Self {
            state,
            history,
            seat,
        }
    }
    pub fn me(&self) -> &PlayerT {
        &self.state.players[self.seat]
    }
    pub fn river(&self, seat: usize) -> impl Iterator<Item = &PaiT> {
        let p = &self.state.players[seat];
        self.history[seat]
            .iter()
            .chain(&p.kawahai[..p.kawahai_len as usize])
    }
    pub fn melds(&self, seat: usize) -> &[MentsuT] {
        let p = &self.state.players[seat];
        &p.mentsu[..p.mentsu_len as usize]
    }
    pub fn scores(&self) -> [i32; 4] {
        std::array::from_fn(|i| self.state.players[i].score)
    }
    pub fn round(&self) -> u32 {
        self.state.bakaze * 4 + self.state.oya
    }
    pub fn wind(&self) -> u32 {
        self.state.get_zikaze(self.seat)
    }
    pub fn honba(&self) -> u32 {
        self.state.tsumobou
    }
    pub fn deposits(&self) -> u32 {
        self.state.riichibou
    }
    pub fn remaining(&self) -> u32 {
        self.state.remain()
    }
    pub fn indicators(&self) -> &[PaiT] {
        self.state.get_dora()
    }
    pub fn can_riichi(&self, index: usize) -> bool {
        let enough = if self.state.player_len == 1 {
            self.me().kawahai_len + 1 < 18
        } else {
            self.remaining() >= 4
        };
        enough
            && index <= self.me().tehai_len as usize
            && self
                .state
                .validate_riichi_with_extra(index, &self.history[self.seat])
                .is_ok()
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Turn {
    Tsumo,
    /// 手牌枚数と等しい位置だけがツモ切り。
    Discard {
        index: usize,
        riichi: bool,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reaction {
    Pass,
    Ron,
    Pon,
    Chi { lowest: u8 },
}

pub struct Offer<'a> {
    pub from: usize,
    pub tile: &'a PaiT,
    pub riichi: bool,
    pub ron: bool,
    pub pon: &'a [MentsuT],
    pub chi: &'a [MentsuT],
}

#[derive(Debug, Clone, Copy)]
pub enum Event<'a> {
    GameStart,
    RoundStart,
    Discard {
        seat: usize,
        tile: &'a PaiT,
    },
    Call {
        seat: usize,
        from: usize,
        meld: &'a MentsuT,
    },
    Win {
        seat: usize,
        from: usize,
        tile: &'a PaiT,
    },
    Rejected(&'static str),
    RoundEnd {
        draw: bool,
        delta: [i32; 4],
    },
    GameEnd,
}

/// 対応する行動は Turn / Reaction に限定する（カン・途中流局なし）。
pub trait Player {
    fn turn(&mut self, view: &View, can_tsumo: bool, seed: u64) -> Result<Turn>;
    fn react(&mut self, view: &View, offer: &Offer) -> Result<Reaction>;
    fn notify(&mut self, _view: &View, _event: Event) {}
}

type DiscardFn = fn(&GameStateT, u64, &History) -> Result<usize>;
pub(crate) struct Common(pub DiscardFn);
impl Player for Common {
    fn turn(&mut self, v: &View, can_tsumo: bool, seed: u64) -> Result<Turn> {
        if can_tsumo {
            return Ok(Turn::Tsumo);
        }
        let index = if v.me().is_riichi {
            v.me().tehai_len as usize
        } else {
            (self.0)(v.state, seed, v.history)?
        };
        Ok(Turn::Discard {
            index,
            riichi: v.can_riichi(index),
        })
    }
    fn react(&mut self, v: &View, offer: &Offer) -> Result<Reaction> {
        if offer.ron {
            return Ok(Reaction::Ron);
        }
        for (options, pon) in [(offer.pon, true), (offer.chi, false)] {
            for m in options {
                let mut trial = v.state.clone();
                trial.operate_fulo(&mut PlayLog::new(), v.seat, m.clone())?;
                if baseline(&trial).1 < v.me().shanten() {
                    return Ok(if pon {
                        Reaction::Pon
                    } else {
                        Reaction::Chi {
                            lowest: m.pai_list[0].pai_num,
                        }
                    });
                }
            }
        }
        Ok(Reaction::Pass)
    }
}

/// 検証用。立直者が出たらそれ以降はツモ切りに切り替える。鳴き・立直はしない。
#[derive(Default)]
pub(crate) struct Mock {
    riichi_seen: bool,
}
impl Player for Mock {
    fn notify(&mut self, _: &View, e: Event) {
        match e {
            Event::RoundStart => self.riichi_seen = false,
            Event::Discard { tile, .. } if tile.is_riichi => self.riichi_seen = true,
            _ => {}
        }
    }
    fn turn(&mut self, v: &View, can_tsumo: bool, _: u64) -> Result<Turn> {
        if can_tsumo {
            return Ok(Turn::Tsumo);
        }
        let index = if self.riichi_seen {
            v.me().tehai_len as usize
        } else {
            baseline(v.state).0
        };
        Ok(Turn::Discard {
            index,
            riichi: false,
        })
    }
    fn react(&mut self, _: &View, o: &Offer) -> Result<Reaction> {
        Ok(if o.ron { Reaction::Ron } else { Reaction::Pass })
    }
}
