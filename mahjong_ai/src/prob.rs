//! 残りツモ回数を考慮した超幾何分布確率計算モジュール。
//!
//! 非復元抽出で `draws_left` 回引くとき、互いに素な複数種類の必要牌を
//! すべて必要枚数以上引ける確率を小状態DP・包除原理で計算し、`HashMap` でメモ化する。
//! 四人打ちの `mj0` 推定値（小数の残り枚数）も丸めずに扱えるよう `f64` API を提供する。

use std::collections::HashMap;

/// 超幾何確率のメモ化キー（0.01枚刻みで量子化、最大5種類）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProbKey {
    pub remaining_wall_x100: u32,
    pub draws_left: u8,
    pub needed: [u8; 5],
    pub avail_x100: [u16; 5],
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

    /// 整数の残り山・残り枚数版の到達確率計算。
    #[inline]
    pub fn calc_all_drawn_prob(
        &mut self,
        remaining_wall: usize,
        draws_left: usize,
        items: &[(u8, u8)],
    ) -> f64 {
        let mut buf = [(0u8, 0.0f64); 8];
        if items.len() <= 8 {
            for (i, &(n, a)) in items.iter().enumerate() {
                buf[i] = (n, a as f64);
            }
            return self.calc_all_drawn_prob_f64(
                remaining_wall as f64,
                draws_left,
                &buf[..items.len()],
            );
        }
        let items_f64: Vec<(u8, f64)> = items.iter().map(|&(n, a)| (n, a as f64)).collect();
        self.calc_all_drawn_prob_f64(remaining_wall as f64, draws_left, &items_f64)
    }

    /// `remaining_wall` 枚中から `draws_left` 枚を引くとき、
    /// `items`（各要素 `(必要枚数, 山の推定残り枚数)`）をすべて必要枚数以上引ける確率を返す。
    ///
    /// 四人打ちの `mj0` 平均値のように `0.0 < avail < 0.5` の小数残り枚数も丸めずに扱う。
    pub fn calc_all_drawn_prob_f64(
        &mut self,
        remaining_wall: f64,
        draws_left: usize,
        items: &[(u8, f64)],
    ) -> f64 {
        if items.is_empty() {
            return 1.0;
        }
        let mut total_needed = 0usize;
        for &(n, a) in items {
            if n == 0 {
                continue;
            }
            if a <= 0.0 {
                return 0.0;
            }
            total_needed += n as usize;
        }
        if total_needed == 0 {
            return 1.0;
        }
        if draws_left < total_needed
            || remaining_wall <= 0.0
            || remaining_wall < total_needed as f64
        {
            return 0.0;
        }

        // 1種類だけの高速パス
        if items.len() == 1 {
            let (n, a) = items[0];
            if n == 1 {
                return calc_at_least_one_f64(remaining_wall, draws_left, a);
            }
            if a < n as f64 {
                return 0.0;
            }
            return calc_single_at_least_f64(remaining_wall, draws_left, a, n as usize);
        }

        // すべて必要枚数1なら包除原理の高速パス
        if items.len() <= 5 && items.iter().all(|&(n, _)| n == 1) {
            let mut avails = [0.0f64; 5];
            let mut key = ProbKey {
                remaining_wall_x100: quantize_x100(remaining_wall),
                draws_left: draws_left.min(255) as u8,
                needed: [0; 5],
                avail_x100: [0; 5],
            };
            let len = items.len();
            for (i, &(_, a)) in items.iter().enumerate() {
                avails[i] = a;
                key.needed[i] = 1;
                key.avail_x100[i] = quantize_x100_u16(a);
            }
            avails[..len].sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            key.avail_x100[..len].sort_unstable();
            if let Some(&cached) = self.map.get(&key) {
                return cached;
            }
            let p = calc_all_at_least_one_f64(remaining_wall, draws_left, &avails[..len]);
            self.map.insert(key, p);
            return p;
        }

        // 一般ケース（最大5種類はメモ化）
        if items.len() <= 5 {
            let mut pairs = [(0u8, 0.0f64); 5];
            let mut len = 0usize;
            for &(n, a) in items {
                if n > 0 {
                    pairs[len] = (n, a);
                    len += 1;
                }
            }
            pairs[..len].sort_by(|x, y| {
                x.0.cmp(&y.0)
                    .then_with(|| x.1.partial_cmp(&y.1).unwrap_or(std::cmp::Ordering::Equal))
            });
            let mut key = ProbKey {
                remaining_wall_x100: quantize_x100(remaining_wall),
                draws_left: draws_left.min(255) as u8,
                needed: [0; 5],
                avail_x100: [0; 5],
            };
            for i in 0..len {
                key.needed[i] = pairs[i].0;
                key.avail_x100[i] = quantize_x100_u16(pairs[i].1);
            }
            if let Some(&cached) = self.map.get(&key) {
                return cached;
            }
            let p = calc_all_dp_f64(remaining_wall, draws_left, &pairs[..len]);
            self.map.insert(key, p);
            return p;
        }

        calc_all_dp_f64(remaining_wall, draws_left, items)
    }
}

#[inline]
fn quantize_x100(v: f64) -> u32 {
    (v.max(0.0) * 100.0).round() as u32
}

#[inline]
fn quantize_x100_u16(v: f64) -> u16 {
    (v.max(0.0) * 100.0).round().min(u16::MAX as f64) as u16
}

/// 1種類（推定残り `avail` 枚）を `draws` 回引いて1枚以上引く確率
#[inline]
fn calc_at_least_one_f64(wall: f64, draws: usize, avail: f64) -> f64 {
    if avail <= 0.0 || draws == 0 || wall <= 0.0 {
        return 0.0;
    }
    if draws as f64 > wall - avail {
        return 1.0;
    }
    let mut miss = 1.0;
    for i in 0..draws {
        let denom = wall - i as f64;
        if denom <= 0.0 {
            return 1.0;
        }
        let num = (wall - avail - i as f64).max(0.0);
        miss *= num / denom;
    }
    (1.0 - miss).clamp(0.0, 1.0)
}

/// 1種類（推定残り `avail` 枚）を `draws` 回引いて `need` 枚以上引く確率
#[inline]
fn calc_single_at_least_f64(wall: f64, draws: usize, avail: f64, need: usize) -> f64 {
    if need == 0 {
        return 1.0;
    }
    if avail <= 0.0 || need > draws || avail < need as f64 {
        return 0.0;
    }
    // 補事象: 0..need 枚しか引かない確率の和
    let mut miss = 0.0;
    for k in 0..need {
        if draws >= k && (wall - avail) >= (draws - k) as f64 {
            miss += hypergeom_pmf_f64(wall, avail, draws, k);
        }
    }
    (1.0 - miss).clamp(0.0, 1.0)
}

/// すべて `need == 1` の場合、包除原理で `P(∩ A_i >= 1)` を高速計算
#[inline]
fn calc_all_at_least_one_f64(wall: f64, draws: usize, avails: &[f64]) -> f64 {
    let k = avails.len();
    let masks = 1usize << k;
    let mut prob = 0.0;
    for mask in 0..masks {
        let mut removed = 0.0;
        let mut bits = 0u32;
        for (i, &a) in avails.iter().enumerate() {
            if (mask & (1 << i)) != 0 {
                removed += a;
                bits += 1;
            }
        }
        let ratio = if draws as f64 > wall - removed {
            0.0
        } else {
            let mut r = 1.0;
            for j in 0..draws {
                let denom = wall - j as f64;
                if denom <= 0.0 {
                    r = 0.0;
                    break;
                }
                let num = (wall - removed - j as f64).max(0.0);
                r *= num / denom;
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

/// 一般ケース（任意の `needed` 配列、`f64` 残り枚数対応）を小状態DPで計算
fn calc_all_dp_f64(wall: f64, draws: usize, items: &[(u8, f64)]) -> f64 {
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
    if total_states > 2048 {
        return items.iter().fold(1.0, |acc, &(n, a)| {
            acc * calc_single_at_least_f64(wall, draws, a, n as usize)
        });
    }

    let mut cur = vec![0.0f64; total_states];
    let mut next = vec![0.0f64; total_states];
    cur[0] = 1.0;

    for draw_idx in 0..draws {
        let rem_wall = wall - draw_idx as f64;
        if rem_wall <= 0.0 {
            break;
        }
        next.fill(0.0);

        for (state, &prob) in cur.iter().enumerate() {
            if prob == 0.0 {
                continue;
            }
            let mut rem = state;
            let mut counts = [0u8; 8];
            for i in 0..k {
                let base = (items[i].0 as usize) + 1;
                let c = rem % base;
                rem /= base;
                counts[i] = c as u8;
            }

            let mut prob_other = 1.0;
            for i in 0..k {
                let n = items[i].0;
                let a = items[i].1;
                let c = counts[i];
                if c < n {
                    let left_i = (a - c as f64).max(0.0);
                    let p_i = (left_i / rem_wall).clamp(0.0, prob_other);
                    if p_i > 0.0 {
                        next[state + strides[i]] += prob * p_i;
                        prob_other -= p_i;
                    }
                }
            }
            if prob_other > 0.0 {
                next[state] += prob * prob_other;
            }
        }
        std::mem::swap(&mut cur, &mut next);
    }

    cur[total_states - 1].clamp(0.0, 1.0)
}

#[inline]
fn hypergeom_pmf_f64(wall: f64, successes: f64, draws: usize, k: usize) -> f64 {
    if k > draws || successes < k as f64 || (draws - k) as f64 > wall - successes {
        return 0.0;
    }
    let mut num = 1.0;
    for i in 0..k {
        num *= (successes - i as f64) / (i + 1) as f64;
    }
    let non_s = wall - successes;
    let miss_draws = draws - k;
    let mut p = num;
    for i in 0..miss_draws {
        p *= (non_s - i as f64) / (wall - i as f64);
    }
    for i in 0..k {
        p *= (draws - i) as f64 / (wall - miss_draws as f64 - i as f64);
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
    fn fractional_avail_is_preserved() {
        let mut cache = ProbCache::default();
        // 山10枚、推定残り0.3枚、1回ツモ => 0.03（丸めて0にならないこと）
        approx_eq(
            cache.calc_all_drawn_prob_f64(10.0, 1, &[(1, 0.3)]),
            0.03,
            1e-12,
        );
        // 2種類とも0.5未満でも正の確率が返ること
        let p = cache.calc_all_drawn_prob_f64(10.0, 3, &[(1, 0.4), (1, 0.3)]);
        assert!(p > 0.0, "expected positive probability, got {p}");
    }

    #[test]
    fn two_tiles_exact() {
        let mut cache = ProbCache::default();
        approx_eq(
            cache.calc_all_drawn_prob(5, 2, &[(1, 2), (1, 1)]),
            0.2,
            1e-12,
        );
        approx_eq(
            cache.calc_all_drawn_prob(5, 3, &[(1, 2), (1, 1)]),
            0.5,
            1e-12,
        );
    }

    #[test]
    fn dp_matches_manual_for_multi_needed() {
        let mut cache = ProbCache::default();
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
