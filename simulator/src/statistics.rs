use crate::strategy::Ai;
use mahjong_core::{agari::Agari, mahjong_generated::open_mahjong::GameStateT};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Stats {
    pub rounds: i64,
    pub draws: i64,
    seats: [Seat; 4],
}
#[derive(Default)]
struct Seat {
    wins: i64,
    points: i64,
    turns: i64,
    ready: i64,
    riichi: i64,
    calls: i64,
    deal_ins: i64,
    yaku: BTreeMap<String, i64>,
    ranks: [i64; 4],
    score: i64,
    net: i64,
}
fn rate(n: i64, d: i64) -> f64 {
    if d == 0 {
        0.0
    } else {
        n as f64 / d as f64
    }
}
impl Stats {
    pub fn win(&mut self, i: usize, a: Agari, turn: i64) {
        let p = &mut self.seats[i];
        p.wins += 1;
        p.points += i64::from(a.score);
        p.turns += turn;
        for (name, _) in a.yaku {
            *p.yaku.entry(name).or_default() += 1;
        }
    }
    pub fn record_ron(&mut self, loser: usize, winners: &[usize]) {
        if !winners.is_empty() {
            self.seats[loser].deal_ins += 1;
        }
    }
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
    pub fn finish_game(&mut self, s: &GameStateT) {
        let mut order = [0, 1, 2, 3];
        order.sort_by_key(|&i| std::cmp::Reverse(s.players[i].score));
        for (rank, i) in order.into_iter().enumerate() {
            let r = &mut self.seats[i];
            r.ranks[rank] += 1;
            r.score += i64::from(s.players[i].score);
            r.net += i64::from(s.players[i].score) - i64::from(s.rule.initial_score);
        }
    }
    pub fn merge(mut self, b: Self) -> Self {
        self.rounds += b.rounds;
        self.draws += b.draws;
        for (r, p) in self.seats.iter_mut().zip(b.seats) {
            r.wins += p.wins;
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
    pub fn players(&self, ais: &[Ai], games: i64) -> Vec<Value> {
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
                    "seat": i, "ai": ai, "wins": p.wins,
                    "win_rate": rate(p.wins,n),
                    "average_win_points": rate(p.points,p.wins),
                    "points_per_round": rate(p.points,n),
                    "average_win_turn": rate(p.turns,p.wins),
                    "tenpai_on_draw_rate": rate(p.ready,self.draws),
                    "riichi_rate": rate(p.riichi,n),
                    "yaku": yaku
                });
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
