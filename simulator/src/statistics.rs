use mahjong_core::{agari::Agari, mahjong_generated::open_mahjong::GameStateT};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// 対局全体の集計。並列実行の順序で結果が変わらないよう、率にせず整数の累計で保持する。
#[derive(Default)]
pub struct Stats {
    /// 総局数（連荘を含む）
    pub rounds: i64,
    /// 流局数
    pub draws: i64,
    /// 席別の集計。起家から順に0〜3。一人打ちでは0だけを使う
    seats: [Seat; 4],
}

/// 1席分の累計。
#[derive(Default)]
struct Seat {
    /// 和了数
    wins: i64,
    rejected: BTreeMap<&'static str, i64>,
    /// 和了点の合計。本場と供託は含まない
    points: i64,
    /// 和了した巡目の合計
    turns: i64,
    /// 流局時に聴牌していた局数
    ready: i64,
    /// 立直が成立した局数。宣言牌でロンされた局は含まない
    riichi: i64,
    /// 副露した局数。同じ局で複数回鳴いても1と数える
    calls: i64,
    /// 放銃した局数
    deal_ins: i64,
    /// 役名ごとの和了数。JSONの出力順を固定するためBTreeMapを使う
    yaku: BTreeMap<String, i64>,
    /// 1位から4位の回数
    ranks: [i64; 4],
    /// 半荘終了時の持ち点の合計
    score: i64,
    /// 開始点からの増減の合計
    net: i64,
}

/// 割合や平均を求める。和了や流局が一度もない場合に備え、分母ゼロは0とする。
fn rate(n: i64, d: i64) -> f64 {
    if d == 0 {
        0.0
    } else {
        n as f64 / d as f64
    }
}

impl Stats {
    pub(crate) fn reject(&mut self, seat: usize, kind: &'static str) {
        *self.seats[seat].rejected.entry(kind).or_default() += 1;
    }
    /// 和了した席の点数・巡目・役を加算する。
    pub fn win(&mut self, i: usize, a: Agari, turn: i64) {
        let p = &mut self.seats[i];
        p.wins += 1;
        p.points += i64::from(a.score);
        p.turns += turn;
        for (name, _) in a.yaku {
            *p.yaku.entry(name).or_default() += 1;
        }
    }

    /// 放銃を記録する。複数人にロンされても放銃は1局と数える。
    pub fn record_ron(&mut self, loser: usize, winners: &[usize]) {
        if !winners.is_empty() {
            self.seats[loser].deal_ins += 1;
        }
    }

    /// 局の終了時に局数と各席の状態を記録する。`seats` は和了者、流局時は聴牌者。
    pub fn finish_round(&mut self, s: &GameStateT, draw: bool, seats: &[usize]) {
        self.rounds += 1;
        self.draws += draw as i64;
        for (i, p) in s.players[..s.player_len as usize].iter().enumerate() {
            let r = &mut self.seats[i];
            r.ready += (draw && seats.contains(&i)) as i64;
            r.riichi += p.is_riichi as i64;
            r.calls += (p.mentsu_len > 0) as i64;
        }
    }

    /// 半荘の終了時に順位と収支を記録する。
    pub fn finish_game(&mut self, s: &GameStateT) {
        let mut order = [0, 1, 2, 3];
        // 安定ソートなので、同点の場合は起家に近い席が上位になる。
        order.sort_by_key(|&i| std::cmp::Reverse(s.players[i].score));
        for (rank, i) in order.into_iter().enumerate() {
            let r = &mut self.seats[i];
            r.ranks[rank] += 1;
            r.score += i64::from(s.players[i].score);
            r.net += i64::from(s.players[i].score) - i64::from(s.rule.initial_score);
        }
    }

    /// 並列に実行した別の対局の集計を合算する。
    pub fn merge(mut self, b: Self) -> Self {
        self.rounds += b.rounds;
        self.draws += b.draws;
        for (r, p) in self.seats.iter_mut().zip(b.seats) {
            r.wins += p.wins;
            for (kind, count) in p.rejected {
                *r.rejected.entry(kind).or_default() += count;
            }
            r.points += p.points;
            r.turns += p.turns;
            r.ready += p.ready;
            r.riichi += p.riichi;
            r.calls += p.calls;
            r.deal_ins += p.deal_ins;
            r.score += p.score;
            r.net += p.net;
            for (a, b) in r.ranks.iter_mut().zip(p.ranks) {
                *a += b;
            }
            for (name, n) in p.yaku {
                *r.yaku.entry(name).or_default() += n;
            }
        }
        self
    }

    /// 席別の率と平均をJSONにする。`games` は半荘数で、順位と最終持ち点の分母に使う。
    pub fn players(&self, ais: &[impl AsRef<str>], games: i64) -> Vec<Value> {
        self.players_with(ais, games, |_| true)
    }

    pub(crate) fn players_with(
        &self,
        ais: &[impl AsRef<str>],
        games: i64,
        diagnostics: impl Fn(usize) -> bool,
    ) -> Vec<Value> {
        ais.iter()
            .enumerate()
            .map(|(i, ai)| {
                let p = &self.seats[i];
                let n = self.rounds;
                let yaku: BTreeMap<_, _> = p
                    .yaku
                    .iter()
                    .map(|(name, &count)| (name, json!({"count":count,"rate":rate(count,p.wins)})))
                    .collect();
                let mut v = json!({
                    "seat": i, "ai": ai.as_ref(), "wins": p.wins,
                    "win_rate": rate(p.wins,n),
                    "average_win_points": rate(p.points,p.wins),
                    "points_per_round": rate(p.points,n),
                    "average_win_turn": rate(p.turns,p.wins),
                    "tenpai_on_draw_rate": rate(p.ready,self.draws),
                    "riichi_rate": rate(p.riichi,n),
                    "yaku": yaku
                });
                if diagnostics(i) || !p.rejected.is_empty() {
                    let mut counts = json!({"riichi":0,"ron":0,"pon":0,"chi":0});
                    for (kind, count) in &p.rejected {
                        counts[*kind] = json!(count);
                    }
                    v["rejected_actions"] = counts;
                }
                // 他家がいないと成立しない指標は四人打ちだけに出力する。
                if ais.len() == 4 {
                    let rank_sum = p
                        .ranks
                        .iter()
                        .enumerate()
                        .map(|(j, r)| (j as i64 + 1) * r)
                        .sum();
                    v["deal_in_rate"] = json!(rate(p.deal_ins, n));
                    v["call_rate"] = json!(rate(p.calls, n));
                    v["ranks"] = json!(p.ranks);
                    v["rank_rates"] = json!(p.ranks.map(|r| rate(r, games)));
                    v["average_rank"] = json!(rate(rank_sum, games));
                    v["average_final_score"] = json!(rate(p.score, games));
                    v["net_per_round"] = json!(rate(p.net, n));
                }
                v
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn empty_rates() {
        assert_eq!(rate(0, 0), 0.0);
    }
    #[test]
    fn double_ron_counts_one_deal_in() {
        let mut stats = Stats::default();
        stats.record_ron(0, &[1, 2]);
        assert_eq!(stats.seats[0].deal_ins, 1);
    }
}
