use mahjong_core::{
    mahjong_generated::open_mahjong::{GameStateT, PaiT, RuleT},
    play_log::PlayLog,
    shanten::PaiState,
};
use serde::Deserialize;
use serde_json::{json, Value as Snapshot};
use wasm_bindgen::prelude::*;

mod snapshot;
#[cfg(test)]
mod tests;

/// 1人打ちモードの最大ツモ巡目（kawahai の固定長20枚を超えないよう18巡で流局にする）。
const SOLO_MAX_DRAWS: u32 = 18;

fn default_players() -> u32 {
    4
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rules {
    kuitan: bool,
    atozuke: bool,
    pinfu_tsumo: bool,
    #[serde(default = "default_players")]
    players: u32,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Action {
    Discard { index: usize },
    Riichi { index: usize },
    Tsumo,
    Ron,
    Pon,
    Pass,
    Ai,
    Next,
}

struct Reaction {
    from: usize,
    tile: PaiT,
    claims: Vec<usize>,
    ron: bool,
    pon: bool,
}
struct Outcome {
    round: [u32; 3],
    message: String,
    finished: bool,
    reveal_ura: bool,
}

#[wasm_bindgen]
pub struct Game {
    state: GameStateT,
    log: PlayLog,
    reaction: Option<Reaction>,
    result: Option<Outcome>,
    // 見送り後は次のツモまで、立直後は局終了までロン不可。
    missed_ron: bool,
}

fn error(e: impl ToString) -> String {
    e.to_string()
}

#[wasm_bindgen]
impl Game {
    #[wasm_bindgen(constructor)]
    pub fn init(rules: &str) -> Result<Game, String> {
        Self::new(serde_json::from_str(rules).map_err(error)?)
    }
    pub fn view(&self) -> String {
        self.snapshot().to_string()
    }
    pub fn apply(&mut self, action: &str) -> Result<String, String> {
        let action = serde_json::from_str(action).map_err(error)?;
        Ok(self.dispatch(action)?.to_string())
    }
}

impl Game {
    fn new(rules: Rules) -> Result<Self, String> {
        // プレイヤー人数は1人（1人打ち）または4人（4人打ち）のみを許容する
        if !matches!(rules.players, 1 | 4) {
            return Err("プレイヤー人数は1または4を指定してください".into());
        }
        let mut state = GameStateT::default();
        let mut log = PlayLog::new();
        let rule = RuleT {
            enable_kuitan: rules.kuitan,
            enable_atozuke: rules.atozuke,
            disable_pinfu_tsumo: !rules.pinfu_tsumo,
            ..RuleT::standard()
        };
        state.create_with_rule(b"OpenMahjong", rules.players, &mut log, rule);
        state.is_non_duplicate = true;
        let mut game = Self {
            state,
            log,
            reaction: None,
            result: None,
            missed_ron: false,
        };
        game.start()?;
        Ok(game)
    }
    fn start(&mut self) -> Result<(), String> {
        self.result = None;
        self.missed_ron = false;
        self.state.shuffle();
        self.state.start(&mut self.log);
        self.draw()
    }
    /// 現在のモードにおける残りツモ回数を返す。
    /// 1人打ちでは河の固定長上限（20枚）を超えないよう18巡で打ち切る。
    pub(crate) fn remaining(&self) -> u32 {
        if self.state.player_len == 1 {
            let p = &self.state.players[0];
            let drawn = p.kawahai_len + u32::from(p.is_tsumo);
            SOLO_MAX_DRAWS
                .saturating_sub(drawn)
                .min(self.state.remain())
        } else {
            self.state.remain()
        }
    }
    fn draw(&mut self) -> Result<(), String> {
        if self.remaining() == 0 {
            let ready = self.state.nagare(&mut self.log);
            self.finish(ready, true, "流局".into());
            return Ok(());
        }
        if self.state.teban == 0 && !self.state.players[0].is_riichi {
            self.missed_ron = false;
        }
        self.state.tsumo(&mut self.log).map_err(error)
    }
    fn finish(&mut self, seats: Vec<usize>, draw: bool, message: String) {
        let reveal_ura = !draw && seats.iter().any(|&i| self.state.players[i].is_riichi);
        // 結果画面では終了した局の表示を保持し、次局の親・場風は開始時に更新する。
        let round = [self.state.bakaze, self.state.oya, self.state.tsumobou];
        let finished = self.state.next_kyoku(&seats, draw);
        self.result = Some(Outcome {
            round,
            message,
            finished,
            reveal_ura,
        });
    }
    fn dispatch(&mut self, action: Action) -> Result<Snapshot, String> {
        if let Some(end) = &self.result {
            if end.finished || !matches!(action, Action::Next) {
                return Err("局は終了しています".into());
            }
            self.start()?;
        } else if self.reaction.is_some() {
            self.respond(action)?;
        } else {
            if self.state.teban != 0 && !matches!(action, Action::Ai) {
                return Err("他家の手番です".into());
            }
            let who = self.state.teban as usize;
            let action = if matches!(action, Action::Ai) {
                self.ai_action()
            } else {
                action
            };
            match action {
                Action::Tsumo => {
                    let win = self.state.tsumo_agari(&mut self.log).map_err(error)?;
                    self.finish(
                        vec![who],
                        false,
                        format!("席{who} ツモ {}点 {}翻 {}符", win.score, win.han, win.fu),
                    );
                }
                Action::Discard { index } | Action::Riichi { index } => {
                    let p = &self.state.players[who];
                    let riichi = matches!(action, Action::Riichi { .. });
                    if index >= p.tehai_len as usize + usize::from(p.is_tsumo)
                        || (riichi && (p.is_riichi || self.remaining() < self.state.player_len))
                    {
                        return Err("打牌できません".into());
                    }
                    let tile = self
                        .state
                        .sutehai(&mut self.log, index, riichi)
                        .map_err(error)?;
                    self.after_discard(who, tile)?;
                }
                _ => return Err("この局面では選択できません".into()),
            }
        }
        Ok(self.snapshot())
    }
    fn ai_action(&self) -> Action {
        if self.state.evaluate_tsumo_agari_score() > 0 {
            return Action::Tsumo;
        }
        let p = &self.state.players[self.state.teban as usize];
        let len = p.tehai_len as usize;
        if p.is_riichi {
            return Action::Discard { index: len };
        }
        // ツモ牌も含めて各打牌後のシャンテンを比較する。
        let mut tiles = p.tehai[..len].to_vec();
        if p.is_tsumo {
            tiles.push(p.tsumohai.clone());
        }
        let index = (0..tiles.len())
            .min_by_key(|&i| {
                let mut hand = tiles.clone();
                hand.remove(i);
                PaiState::from(&hand).get_shanten(p.mentsu_len as usize)
            })
            .unwrap_or(len);
        Action::Discard { index }
    }
    fn after_discard(&mut self, from: usize, tile: PaiT) -> Result<(), String> {
        let player_len = self.state.player_len as usize;
        let claims: Vec<_> = (1..player_len)
            .filter(|&i| i != from && self.state.check_ron(i, &tile).is_some())
            .collect();
        let ron = from != 0 && !self.missed_ron && self.state.check_ron(0, &tile).is_some();
        let pon = from != 0
            && claims.is_empty()
            && self.state.remain() > 0
            && !self.state.check_pon(0, &tile).is_empty();
        if ron || pon {
            self.reaction = Some(Reaction {
                from,
                tile,
                claims,
                ron,
                pon,
            });
            Ok(())
        } else {
            self.resolve(from, &tile, claims)
        }
    }
    fn respond(&mut self, action: Action) -> Result<(), String> {
        let r = self.reaction.as_ref().unwrap();
        let action = match action {
            Action::Ai if r.ron => Action::Ron,
            Action::Ai => Action::Pass,
            a => a,
        };
        match action {
            Action::Pon if r.pon => {
                let meld = self.state.check_pon(0, &r.tile).remove(0);
                self.state
                    .operate_fulo(&mut self.log, 0, meld)
                    .map_err(error)?;
                self.missed_ron |= r.ron;
                self.reaction = None;
                Ok(())
            }
            Action::Pass | Action::Ron if r.ron || matches!(action, Action::Pass) => {
                let mut r = self.reaction.take().unwrap();
                if matches!(action, Action::Ron) {
                    r.claims.push(0)
                } else {
                    self.missed_ron |= r.ron;
                }
                self.resolve(r.from, &r.tile, r.claims)
            }
            _ => Err("選択できない応答です".into()),
        }
    }
    fn resolve(&mut self, from: usize, tile: &PaiT, claims: Vec<usize>) -> Result<(), String> {
        if claims.is_empty() {
            return self.draw();
        }
        let wins = self
            .state
            .ron_claims(&mut self.log, from, tile, &claims)
            .map_err(error)?;
        let message = wins
            .iter()
            .map(|(i, w)| format!("席{i} ロン {}点 {}翻 {}符", w.score, w.han, w.fu))
            .collect::<Vec<_>>()
            .join(" / ");
        self.finish(wins.iter().map(|w| w.0).collect(), false, message);
        Ok(())
    }
}
