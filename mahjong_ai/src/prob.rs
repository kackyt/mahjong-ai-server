//! 残りツモ回数を考慮した超幾何分布確率計算モジュール。
//!
//! 非復元抽出で `draws_left` 回引くとき、互いに素な複数種類の必要牌を
//! すべて必要枚数以上引ける確率を小状態DPで厳密計算し、`HashMap` でメモ化する。

use std::collections::HashMap;

/// 超幾何確率のメモ化キー（最大5種類・合計必要枚数も通常 ≤ 5）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProbKey {
    pub remaining_wall: u16,
    pub draws_left: u8,
    pub needed: [u8; 5],
    pub avail: [u8; 5],
}

/// 探索1回分の確率メモ化キャッシュ
#[derive(Default)]
pub struct ProbCache {
    map: HashMap<ProbKey, f64>,
}

impl ProbCache {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            map: HashMap::with_capacity(cap),
        }
    }

    #[inline]
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// `remaining_wall` 枚中から `draws_left` 枚を引くとき、
    /// `items`（各要素 `(必要枚数, 山の残り枚数)`）をすべて必要枚数以上引ける確率を返す。
    ///
    /// `items` の要素数が6以上の場合は先頭から独立近似ではなく厳密DPを直接呼ぶ。
    pub fn calc_all_drawn_prob(
        &mut self,
        remaining_wall: usize,
        draws_left: usize,
        items: &[(u8, u8)],
    ) -> f64 {
        if items.is_empty() {
            return 1.0;
        }
        let mut total_needed = 0usize;
        for &(n, a) in items {
            if n == 0 {
                continue;
            }
            if n > a {
                return 0.0;
            }
            total_needed += n as usize;
        }
        if total_needed == 0 {
            return 1.0;
        }
        if draws_left < total_needed || remaining_wall < total_needed {
            return 0.0;
        }
        if draws_left >= remaining_wall {
            return 1.0;
        }

        // 1種類だけの高速パス（包除不要）
        if items.len() == 1 {
            let (n, a) = items[0];
            if n == 1 {
                return calc_at_least_one(remaining_wall, draws_left, a as usize);
            }
            return calc_single_at_least(remaining_wall, draws_left, a as usize, n as usize);
        }

        // すべて必要枚数1なら包除原理の高速パス
        if items.len() <= 5 && items.iter().all(|&(n, _)| n == 1) {
            let mut key = ProbKey {
                remaining_wall: remaining_wall as u16,
                draws_left: draws_left as u8,
                needed: [0; 5],
                avail: [0; 5],
            };
            let mut len = 0usize;
            for &(_, a) in items {
                key.needed[len] = 1;
                key.avail[len] = a;
                len += 1;
            }
            key.avail[..len].sort_unstable();
            if let Some(&cached) = self.map.get(&key) {
                return cached;
            }
            let p = calc_all_at_least_one(remaining_wall, draws_left, &key.avail[..len]);
            self.map.insert(key, p);
            return p;
        }

        // 一般ケース（最大5種類はメモ化）
        if items.len() <= 5 {
            let mut pairs = [(0u8, 0u8); 5];
            let mut len = 0usize;
            for &(n, a) in items {
                if n > 0 {
                    pairs[len] = (n, a);
                    len += 1;
                }
            }
            pairs[..len].sort_unstable();
            let mut key = ProbKey {
                remaining_wall: remaining_wall as u16,
                draws_left: draws_left as u8,
                needed: [0; 5],
                avail: [0; 5],
            };
            for i in 0..len {
                key.needed[i] = pairs[i].0;
                key.avail[i] = pairs[i].1;
            }
            if let Some(&cached) = self.map.get(&key) {
                return cached;
            }
            let p = calc_all_dp(remaining_wall, draws_left, &pairs[..len]);
            self.map.insert(key, p);
            return p;
        }

        calc_all_dp(remaining_wall, draws_left, items)
    }
}

/// 1種類（残り `avail` 枚）を `draws` 回引いて1枚以上引く確率: `1 - C(N-a, d) / C(N, d)`
#[inline]
fn calc_at_least_one(wall: usize, draws: usize, avail: usize) -> f64 {
    if draws > wall.saturating_sub(avail) {
        return 1.0;
    }
    let mut miss = 1.0;
    for i in 0..draws {
        miss *= (wall - avail - i) as f64 / (wall - i) as f64;
    }
    (1.0 - miss).clamp(0.0, 1.0)
}

/// 1種類（残り `avail` 枚）を `draws` 回引いて `need` 枚以上引く確率
#[inline]
fn calc_single_at_least(wall: usize, draws: usize, avail: usize, need: usize) -> f64 {
    if need > avail || need > draws {
        return 0.0;
    }
    // 補事象: 0..need 枚しか引かない確率の和
    let mut miss = 0.0;
    for k in 0..need {
        if draws >= k && (wall - avail) >= (draws - k) {
            miss += hypergeom_pmf(wall, avail, draws, k);
        }
    }
    (1.0 - miss).clamp(0.0, 1.0)
}

/// すべて `need == 1` の場合、包除原理で `P(∩ A_i >= 1)` を高速計算
#[inline]
fn calc_all_at_least_one(wall: usize, draws: usize, avails: &[u8]) -> f64 {
    let k = avails.len();
    let masks = 1usize << k;
    let mut prob = 0.0;
    for mask in 0..masks {
        let mut removed = 0usize;
        let mut bits = 0u32;
        for (i, &a) in avails.iter().enumerate() {
            if (mask & (1 << i)) != 0 {
                removed += a as usize;
                bits += 1;
            }
        }
        let ratio = if draws > wall.saturating_sub(removed) {
            0.0
        } else {
            let mut r = 1.0;
            for j in 0..draws {
                r *= (wall - removed - j) as f64 / (wall - j) as f64;
            }
            r
        };
        if bits % 2 == 0 {
            prob += ratio;
        } else {
            prob -= ratio;
        }
    }
    prob.clamp(0.0, 1.0)
}

/// 一般ケース（任意の `needed` 配列）を小状態DPで厳密計算
fn calc_all_dp(wall: usize, draws: usize, items: &[(u8, u8)]) -> f64 {
    // 各種類の状態数 = needed[i] + 1（上限 capped）
    let mut strides = [1usize; 8];
    let mut total_states = 1usize;
    let k = items.len();
    if k > 8 {
        return 0.0;
    }
    for i in 0..k {
        strides[i] = total_states;
        total_states *= (items[i].0 as usize) + 1;
    }
    // 状態数が異常に大きい場合は独立近似にフォールバック
    if total_states > 2048 {
        return items.iter().fold(1.0, |acc, &(n, a)| {
            acc * calc_single_at_least(wall, draws, a as usize, n as usize)
        });
    }

    let mut cur = vec![0.0f64; total_states];
    let mut next = vec![0.0f64; total_states];
    cur[0] = 1.0;

    let mut total_target_avail = 0usize;
    for &(_, a) in items {
        total_target_avail += a as usize;
    }

    for draw_idx in 0..draws {
        let rem_wall = (wall - draw_idx) as f64;
        next.fill(0.0);

        for (state, &prob) in cur.iter().enumerate() {
            if prob == 0.0 {
                continue;
            }
            let mut rem = state;
            let mut used_target = 0usize;
            let mut counts = [0u8; 8];
            for i in 0..k {
                let base = (items[i].0 as usize) + 1;
                let c = rem % base;
                rem /= base;
                counts[i] = c as u8;
                used_target += c;
            }

            let mut prob_other = 1.0;
            for i in 0..k {
                let n = items[i].0;
                let a = items[i].1 as usize;
                let c = counts[i];
                if c < n {
                    let left_i = a - c as usize;
                    let p_i = (left_i as f64) / rem_wall;
                    if p_i > 0.0 {
                        next[state + strides[i]] += prob * p_i;
                        prob_other -= p_i;
                    }
                } else {
                    // すでに必要枚数を満たした種類の残り枚数は「その他」と同じ遷移先
                    let _ = used_target;
                }
            }
            if prob_other > 0.0 {
                next[state] += prob * prob_other;
            }
        }
        std::mem::swap(&mut cur, &mut next);
        let _ = total_target_avail;
    }

    cur[total_states - 1].clamp(0.0, 1.0)
}

#[inline]
fn hypergeom_pmf(wall: usize, successes: usize, draws: usize, k: usize) -> f64 {
    if k > successes || k > draws || draws - k > wall - successes {
        return 0.0;
    }
    let mut num = 1.0;
    for i in 0..k {
        num *= (successes - i) as f64 / (i + 1) as f64;
    }
    let non_s = wall - successes;
    let miss_draws = draws - k;
    let mut p = num;
    for i in 0..miss_draws {
        p *= (non_s - i) as f64 / (wall - i) as f64;
    }
    for i in 0..k {
        p *= (draws - i) as f64 / (wall - miss_draws - i) as f64;
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f64, b: f64, eps: f64) {
        assert!(
            (a - b).abs() < eps,
            "expected {b}, got {a} (diff={})",
            (a - b).abs()
        );
    }

    #[test]
    fn single_tile_prob() {
        let mut cache = ProbCache::default();
        // 山10枚、残り牌4枚、1回ツモ => 0.4
        approx_eq(cache.calc_all_drawn_prob(10, 1, &[(1, 4)]), 0.4, 1e-12);
        // 山10枚、残り牌4枚、2回ツモ => 1 - (6/10)*(5/9) = 2/3
        approx_eq(
            cache.calc_all_drawn_prob(10, 2, &[(1, 4)]),
            1.0 - (6.0 / 10.0) * (5.0 / 9.0),
            1e-12,
        );
        // 山10枚、残り牌2枚、2枚とも引く、2回ツモ => (2/10)*(1/9) = 1/45
        approx_eq(
            cache.calc_all_drawn_prob(10, 2, &[(2, 2)]),
            2.0 / 90.0,
            1e-12,
        );
    }

    #[test]
    fn two_tiles_exact() {
        let mut cache = ProbCache::default();
        // 山5枚、A=2枚, B=1枚、2回ツモでA>=1 & B>=1 => 2*(2*1)/(5*4) = 0.2
        approx_eq(
            cache.calc_all_drawn_prob(5, 2, &[(1, 2), (1, 1)]),
            0.2,
            1e-12,
        );
        // 山5枚、A=2枚, B=1枚、3回ツモ:
        // P(A=0)=C(3,3)/C(5,3)=1/10, P(B=0)=C(4,3)/C(5,3)=4/10, P(A=0&B=0)=0 => 0.5
        approx_eq(
            cache.calc_all_drawn_prob(5, 3, &[(1, 2), (1, 1)]),
            0.5,
            1e-12,
        );
    }

    #[test]
    fn dp_matches_manual_for_multi_needed() {
        let mut cache = ProbCache::default();
        // 山6枚、A=2枚(必要2), B=2枚(必要1)、3回ツモ
        // 有効な引き: Aを2枚 & Bを1枚 -> C(2,2)*C(2,1)/C(6,3) = 2/20 = 0.1
        approx_eq(
            cache.calc_all_drawn_prob(6, 3, &[(2, 2), (1, 2)]),
            0.1,
            1e-12,
        );
    }

    #[test]
    fn edge_cases() {
        let mut cache = ProbCache::default();
        assert_eq!(cache.calc_all_drawn_prob(10, 5, &[]), 1.0);
        assert_eq!(cache.calc_all_drawn_prob(10, 1, &[(2, 2)]), 0.0);
        assert_eq!(cache.calc_all_drawn_prob(10, 5, &[(3, 2)]), 0.0);
        assert_eq!(cache.calc_all_drawn_prob(10, 10, &[(1, 1)]), 1.0);
    }
}
