//! 14枚一括完成形探索と軽量ヒューリスティックによる高速打牌評価エンジン。
//!
//! 候補ごとに全完成形を列挙し直す代わりに、14枚の手牌に対して1回だけ
//! 完成形を列挙し、ノイズ除外・同一待ち(`wait_key`)の重複排除を行ったうえで
//! その完成形に不要な各打牌候補の期待値へ決定的に集計する。

use crate::fast_agari::{
    best_agari_score_from_counts, score_chiitoi_expected, score_kokushi, score_standard_expected,
    AgariContext, CompactMentsu,
};
use crate::prob::ProbCache;
use crate::state::AIStateWrapper;
use mahjong_core::shanten::PaiState;
use std::collections::HashMap;

/// 国士無双を構成する么九牌13種のインデックス
const YAOCHUU_TILES: [usize; 13] = [0, 8, 9, 17, 18, 26, 27, 28, 29, 30, 31, 32, 33];

/// 評価関数の調整パラメータ
#[derive(Debug, Clone, Copy)]
pub struct EvalConfig {
    /// 完成形探索を開始する最大シャンテン数（これより遠い場合は軽量評価で即決）
    pub max_search_shanten: i32,
    /// 聴牌・1シャンテン時の探索マージン（`max_need = min_shanten + 1 + near_need_margin`）
    pub near_need_margin: i32,
    /// 2シャンテン以上の探索マージン（`max_need = min_shanten + 1 + far_need_margin`）
    pub far_need_margin: i32,
    /// 期待値計算における `p` の線形重み
    pub w_linear: f64,
    /// 期待値計算における `p^2` の重み
    pub w_quad: f64,
    /// 四人打ちでフリテンになる完成形に掛ける係数
    pub furiten_penalty: f64,
    /// 残りツモ回数の上限（序盤の探索幅と評価スケールを安定させる）
    pub max_draws_left: usize,
    /// 確率がこの値以下の完成形は和了計算をスキップする
    pub min_prob: f64,
    /// 最良候補の期待値に対する下限比率（ノイズ完成形を除外）
    pub prob_ratio_threshold: f64,
}

impl Default for EvalConfig {
    fn default() -> Self {
        Self {
            max_search_shanten: 3,
            near_need_margin: 1,
            far_need_margin: 0,
            w_linear: 0.75,
            w_quad: 0.25,
            furiten_penalty: 0.33,
            max_draws_left: 7,
            min_prob: 1e-7,
            prob_ratio_threshold: 0.0,
        }
    }
}

/// 14枚一括探索で収集された完成形候補
struct CompletedCandidate {
    target_counts: [u8; 34],
    wait_key: u64,
    ev: f64,
    #[allow(dead_code)]
    diff: u8,
}

/// 不足牌 `(tile_id, need_count)` を衝突なしで `u64` にパックする（最大8種類）。
#[inline]
fn pack_wait_key(tiles: &[u8], items: &[(u8, u8)]) -> u64 {
    let len = tiles.len().min(8);
    let mut pairs = [0u8; 8];
    for i in 0..len {
        let t = tiles[i] & 0x3F;
        let n = (items[i].0.saturating_sub(1)) & 0x03;
        pairs[i] = t | (n << 6);
    }
    pairs[..len].sort_unstable();
    let mut key = 0u64;
    for (i, &b) in pairs[..len].iter().enumerate() {
        key |= (b as u64) << (i * 8);
    }
    key
}

/// 候補ごとのスコアを返す。`unique_candidates` の順序で決定的に計算される。
pub fn evaluate_candidates(
    wrapper: &AIStateWrapper,
    unique_candidates: &[usize],
    config: &EvalConfig,
) -> Vec<(usize, f64)> {
    let gs = wrapper.game_state;
    let teban = gs.teban as usize;
    let myself = &gs.players[teban];
    let n_naki = myself.mentsu_len as usize;
    let is_solo = gs.player_len == 1;

    // 残りツモ回数の計算（一人打ちは18巡で流局）
    let discarded_self = myself.kawahai_len as usize;
    let raw_draws_left = if is_solo {
        18usize.saturating_sub(discarded_self).max(1)
    } else {
        (gs.remain() as usize / 4).max(1)
    };
    let draws_left = raw_draws_left.min(config.max_draws_left);

    // 残り山枚数（一人打ちは厳密値、四人打ちは mj0 推定値の合計を小数のまま保持）
    let remaining_wall_f64: f64 = if is_solo {
        wrapper.remain_counts.iter().map(|&c| c as f64).sum::<f64>()
    } else {
        wrapper.nokorihai.iter().copied().sum::<f64>()
    }
    .max(1.0);

    // 牌の推定残り枚数（四人打ちでは 0.0 < nokorihai < 0.5 も丸めずに保持）
    let mut avail_f64 = [0.0f64; 34];
    for (i, slot) in avail_f64.iter_mut().enumerate() {
        *slot = if is_solo {
            wrapper.remain_counts[i] as f64
        } else {
            wrapper.nokorihai[i].max(0.0)
        };
    }
    // 存在可能性の上限チェック用（公開情報ベースの厳密残枚数）
    let max_remain = &wrapper.remain_counts;

    let hand_14 = &wrapper.my_tehai_counts;
    let mut pstate = make_pai_state(hand_14);

    // 各打牌候補を切った後のシャンテン数を計算し、最小シャンテン数を求める
    let mut shanten_after = vec![99i32; unique_candidates.len()];
    let mut min_shanten = 99i32;
    for (idx, &pai) in unique_candidates.iter().enumerate() {
        if hand_14[pai] == 0 {
            continue;
        }
        add_pai_state(&mut pstate, pai, -1);
        let s = pstate.get_shanten(n_naki);
        add_pai_state(&mut pstate, pai, 1);
        shanten_after[idx] = s;
        if s < min_shanten {
            min_shanten = s;
        }
    }

    // 4シャンテン以上は探索を打ち切り、受け入れ枚数＋牌価値の軽量評価で即決
    if min_shanten > config.max_search_shanten {
        return eval_heuristic(
            wrapper,
            unique_candidates,
            &shanten_after,
            min_shanten,
            &avail_f64,
            n_naki,
        );
    }

    // 門前かつリーチ可能な場合はリーチ1翻を仮定する
    let assume_riichi = n_naki == 0 && (is_solo || myself.score >= 1000) && raw_draws_left >= 1;
    let agari_ctx = AgariContext::from_game_state(gs, teban, assume_riichi);

    // 聴牌時：厳密なツモ和了確率 × 裏ドラ・一発期待値込み平均打点
    if min_shanten == 0 {
        if let Some(res) = eval_tenpai(
            wrapper,
            unique_candidates,
            &shanten_after,
            hand_14,
            &avail_f64,
            remaining_wall_f64,
            raw_draws_left,
            n_naki,
            is_solo,
            assume_riichi,
            &agari_ctx,
            config,
        ) {
            return res;
        }
        return eval_heuristic(
            wrapper,
            unique_candidates,
            &shanten_after,
            min_shanten,
            &avail_f64,
            n_naki,
        );
    }

    // 1シャンテン時：1手先の聴牌形まで展開した厳密期待値 DP
    if min_shanten == 1 {
        if let Some(res) = eval_iishanten(
            wrapper,
            unique_candidates,
            &shanten_after,
            hand_14,
            &avail_f64,
            remaining_wall_f64,
            raw_draws_left,
            n_naki,
            is_solo,
            assume_riichi,
            &agari_ctx,
            config,
        ) {
            return res;
        }
        return eval_heuristic(
            wrapper,
            unique_candidates,
            &shanten_after,
            min_shanten,
            &avail_f64,
            n_naki,
        );
    }

    let margin = if min_shanten == 2 {
        1
    } else {
        config.far_need_margin
    };
    let max_need = ((min_shanten + 1 + margin).max(1) as usize).min(draws_left);
    let mut completed: Vec<CompletedCandidate> = Vec::with_capacity(256);
    let mut prob_cache = ProbCache::with_capacity(256);

    let needed_groups = 4usize.saturating_sub(n_naki);

    // 1. 通常手（4面子1雀頭）の一括探索
    let mut cand_mentsu: Vec<CompactMentsu> = Vec::with_capacity(48);
    // 刻子候補（手牌に1枚以上あり、合計4枚以内で揃えられる）
    for i in 0..34 {
        if hand_14[i] >= 1 && hand_14[i] + max_remain[i] >= 3 {
            cand_mentsu.push(CompactMentsu::koutsu(i as u8));
        }
    }
    // 順子候補（3枚のうち少なくとも1枚が手牌にあり、3枚すべて存在し得る）
    for suit in 0..3 {
        let base = suit * 9;
        for r in 0..7 {
            let p0 = base + r;
            let p1 = p0 + 1;
            let p2 = p0 + 2;
            if hand_14[p0] == 0 && hand_14[p1] == 0 && hand_14[p2] == 0 {
                continue;
            }
            let ok0 = hand_14[p0] > 0 || (max_remain[p0] > 0 && avail_f64[p0] > 0.0);
            let ok1 = hand_14[p1] > 0 || (max_remain[p1] > 0 && avail_f64[p1] > 0.0);
            let ok2 = hand_14[p2] > 0 || (max_remain[p2] > 0 && avail_f64[p2] > 0.0);
            if ok0 && ok1 && ok2 {
                cand_mentsu.push(CompactMentsu::shuntsu(p0 as u8));
            }
        }
    }

    let mut chosen = [CompactMentsu::atama(0); 5];
    let mut cur_counts = [0u8; 34];

    let mut search_ctx = StandardSearch {
        wrapper,
        completed: &mut completed,
        agari_ctx: &agari_ctx,
        prob_cache: &mut prob_cache,
        cand_mentsu: &cand_mentsu,
        max_remain,
        avail_f64: &avail_f64,
        hand_14,
        remaining_wall_f64,
        draws_left,
        max_need,
        is_solo,
        config,
    };

    search_standard_rec(
        &mut search_ctx,
        &mut chosen,
        &mut cur_counts,
        0,
        needed_groups,
        0,
        0,
    );

    // 2. 七対子・国士無双の評価（門前のみ）
    if n_naki == 0 {
        search_chiitoi(
            wrapper,
            &mut completed,
            &agari_ctx,
            &mut prob_cache,
            max_remain,
            &avail_f64,
            hand_14,
            remaining_wall_f64,
            draws_left,
            max_need,
            is_solo,
            config,
        );

        search_kokushi(
            wrapper,
            &mut completed,
            &agari_ctx,
            &mut prob_cache,
            max_remain,
            &avail_f64,
            hand_14,
            remaining_wall_f64,
            draws_left,
            max_need,
            is_solo,
            config,
        );
    }

    // 有効な完成形が1つもなかった場合は軽量評価へフォールバック
    if completed.is_empty() {
        return eval_heuristic(
            wrapper,
            unique_candidates,
            &shanten_after,
            min_shanten,
            &avail_f64,
            n_naki,
        );
    }

    // ノイズ完成形を除外（最良候補の期待値に対する比率で足切り）
    let best_ev = completed.iter().map(|c| c.ev).fold(0.0f64, f64::max);
    let ev_threshold = best_ev * config.prob_ratio_threshold;
    let active: Vec<&CompletedCandidate> =
        completed.iter().filter(|c| c.ev > ev_threshold).collect();

    if active.is_empty() {
        return eval_heuristic(
            wrapper,
            unique_candidates,
            &shanten_after,
            min_shanten,
            &avail_f64,
            n_naki,
        );
    }

    // 各打牌候補について、同じ wait_key は最大 ev の1件のみ採用し、キー順で決定的に合算
    let mut best_by_wait: HashMap<u64, f64> = HashMap::with_capacity(active.len());
    let mut keys: Vec<u64> = Vec::with_capacity(active.len());
    let mut results = Vec::with_capacity(unique_candidates.len());

    for (cidx, &d) in unique_candidates.iter().enumerate() {
        // 2〜3シャンテンでは無駄なシャンテン戻し打牌に加算しない
        if shanten_after[cidx] > min_shanten {
            results.push((d, -1e9 - shanten_after[cidx] as f64));
            continue;
        }
        best_by_wait.clear();
        for cand in &active {
            if hand_14[d] > cand.target_counts[d] {
                best_by_wait
                    .entry(cand.wait_key)
                    .and_modify(|v| {
                        if cand.ev > *v {
                            *v = cand.ev;
                        }
                    })
                    .or_insert(cand.ev);
            }
        }
        keys.clear();
        keys.extend(best_by_wait.keys().copied());
        keys.sort_unstable();
        let mut total = 0.0;
        for &k in &keys {
            total += best_by_wait[&k];
        }
        results.push((d, total));
    }

    results
}

/// 残り山 `wall` 枚・残りツモ `draws` 回・待ち `machi` 枚で1枚以上引く確率（小数対応）
#[inline]
fn prob_draw_any_f64(wall: f64, draws: usize, machi: f64) -> f64 {
    if machi <= 0.0 || draws == 0 || wall <= 0.0 {
        return 0.0;
    }
    if draws as f64 > wall - machi {
        return 1.0;
    }
    let mut miss = 1.0;
    for i in 0..draws {
        let denom = wall - i as f64;
        if denom <= 0.0 {
            return 1.0;
        }
        let num = (wall - machi - i as f64).max(0.0);
        miss *= num / denom;
    }
    (1.0 - miss).clamp(0.0, 1.0)
}

/// 聴牌している13枚手牌 `hand_13` の `(合計待ち枚数, 加重平均期待打点, フリテン有無)` を計算する。
/// 役なし（スコア0）の牌は合法和了ではないため、待ち枚数と平均打点から除外する。
#[allow(clippy::too_many_arguments)]
fn eval_tenpai_13(
    wrapper: &AIStateWrapper,
    hand_13: &mut [u8; 34],
    pstate: &mut PaiState,
    avail_f64: &[f64; 34],
    remaining_wall: f64,
    n_naki: usize,
    is_solo: bool,
    assume_riichi: bool,
    agari_ctx: &AgariContext,
) -> (f64, f64, bool) {
    let mut machi_total = 0.0f64;
    let mut score_sum = 0.0f64;
    let mut is_furiten = false;
    let mut legal_wins = [(0u8, 0.0f64, 0.0f64); 13];
    let mut win_len = 0usize;
    let mut local_ctx = *agari_ctx;

    for (w, &left) in avail_f64.iter().enumerate() {
        if left <= 0.0 || hand_13[w] >= 4 {
            continue;
        }
        add_pai_state(pstate, w, 1);
        let is_win = pstate.get_shanten(n_naki) == -1;
        add_pai_state(pstate, w, -1);
        if !is_win {
            continue;
        }

        // 合法和了（役あり・スコア > 0）のみを待ち枚数・平均打点に含める
        hand_13[w] += 1;
        local_ctx.red_count = local_ctx.red_count_for_hand(hand_13);
        let base_s = best_agari_score_from_counts(&local_ctx, hand_13, w as u8, n_naki, true, 0.0);
        hand_13[w] -= 1;

        if base_s <= 0.0 {
            continue;
        }

        machi_total += left;
        if !is_solo && wrapper.discarded[w] {
            is_furiten = true;
        }
        if win_len < 13 {
            legal_wins[win_len] = (w as u8, left, base_s);
            win_len += 1;
        }
    }

    if machi_total <= 0.0 {
        return (0.0, 0.0, is_furiten);
    }

    if assume_riichi && remaining_wall > 0.0 {
        let ippatsu_prob = (machi_total / remaining_wall).min(1.0);
        for &(w, left, _) in &legal_wins[..win_len] {
            hand_13[w as usize] += 1;
            local_ctx.red_count = local_ctx.red_count_for_hand(hand_13);
            let s =
                best_agari_score_from_counts(&local_ctx, hand_13, w, n_naki, true, ippatsu_prob);
            hand_13[w as usize] -= 1;
            score_sum += left * s;
        }
    } else {
        for &(_, left, base_s) in &legal_wins[..win_len] {
            score_sum += left * base_s;
        }
    }

    (machi_total, score_sum / machi_total, is_furiten)
}

/// 聴牌時の厳密期待値評価
#[allow(clippy::too_many_arguments)]
fn eval_tenpai(
    wrapper: &AIStateWrapper,
    unique_candidates: &[usize],
    shanten_after: &[i32],
    hand_14: &[u8; 34],
    avail_f64: &[f64; 34],
    remaining_wall: f64,
    raw_draws_left: usize,
    n_naki: usize,
    is_solo: bool,
    assume_riichi: bool,
    agari_ctx: &AgariContext,
    config: &EvalConfig,
) -> Option<Vec<(usize, f64)>> {
    let mut work = *hand_14;
    let mut pstate = make_pai_state(hand_14);
    let mut results = Vec::with_capacity(unique_candidates.len());
    let mut any_live = false;

    for (idx, &d) in unique_candidates.iter().enumerate() {
        if shanten_after[idx] > 0 {
            results.push((d, -1e9 - shanten_after[idx] as f64));
            continue;
        }
        work[d] -= 1;
        add_pai_state(&mut pstate, d, -1);
        let (machi, avg_score, is_furiten) = eval_tenpai_13(
            wrapper,
            &mut work,
            &mut pstate,
            avail_f64,
            remaining_wall,
            n_naki,
            is_solo,
            assume_riichi,
            agari_ctx,
        );
        work[d] += 1;
        add_pai_state(&mut pstate, d, 1);

        if machi > 0.0 {
            any_live = true;
            let p_win = prob_draw_any_f64(remaining_wall, raw_draws_left, machi);
            let mut ev = p_win * avg_score;
            if is_furiten {
                ev *= config.furiten_penalty;
            }
            results.push((d, ev));
        } else {
            results.push((d, 0.0));
        }
    }

    if any_live {
        Some(results)
    } else {
        None
    }
}

/// 1シャンテン時の1手先厳密期待値 DP 評価
#[allow(clippy::too_many_arguments)]
fn eval_iishanten(
    wrapper: &AIStateWrapper,
    unique_candidates: &[usize],
    shanten_after: &[i32],
    hand_14: &[u8; 34],
    avail_f64: &[f64; 34],
    remaining_wall: f64,
    raw_draws_left: usize,
    n_naki: usize,
    is_solo: bool,
    assume_riichi: bool,
    agari_ctx: &AgariContext,
    config: &EvalConfig,
) -> Option<Vec<(usize, f64)>> {
    if raw_draws_left <= 1 {
        return None;
    }

    let mut work = *hand_14;
    let mut pstate = make_pai_state(hand_14);
    let mut tmp_avail = *avail_f64;
    let mut results = Vec::with_capacity(unique_candidates.len());
    let mut any_positive = false;

    for (idx, &d) in unique_candidates.iter().enumerate() {
        if shanten_after[idx] > 1 {
            results.push((d, -1e9 - shanten_after[idx] as f64));
            continue;
        }

        work[d] -= 1;
        add_pai_state(&mut pstate, d, -1);

        // 1. 有効牌 u（引くと聴牌する牌）を列挙
        let mut u_list = [(0u8, 0.0f64); 34];
        let mut u_len = 0usize;
        let mut u_total = 0.0f64;
        for (u, &left) in avail_f64.iter().enumerate() {
            if left <= 0.0 || work[u] >= 4 {
                continue;
            }
            add_pai_state(&mut pstate, u, 1);
            let is_tenpai = pstate.get_shanten(n_naki) == 0;
            add_pai_state(&mut pstate, u, -1);
            if is_tenpai {
                u_list[u_len] = (u as u8, left);
                u_len += 1;
                u_total += left;
            }
        }

        if u_total <= 0.0 {
            work[d] += 1;
            add_pai_state(&mut pstate, d, 1);
            results.push((d, 0.0));
            continue;
        }

        // 2. 各巡目 t (1..D) に初めて有効牌集合を引く確率 p_first[t] を O(D) で計算
        let max_t = raw_draws_left.min(remaining_wall.ceil() as usize);
        let mut p_first = [0.0f64; 19];
        let mut p_miss = 1.0f64;
        for (t, pf) in p_first.iter_mut().enumerate().take(max_t).skip(1) {
            let denom = remaining_wall - (t - 1) as f64;
            if denom <= 0.0 {
                break;
            }
            *pf = p_miss * (u_total / denom).clamp(0.0, 1.0);
            let non_u = (remaining_wall - u_total).max(0.0);
            if non_u < t as f64 {
                p_miss = 0.0;
            } else {
                p_miss *= (non_u - (t - 1) as f64) / denom;
            }
        }

        // 3. 各有効牌 u について、引いた後の最善聴牌形 (M_u, S_u) を計算して期待値を積算
        let mut ev_total = 0.0f64;
        let inv_u = 1.0 / u_total;
        for &(u_b, u_left) in &u_list[..u_len] {
            let u = u_b as usize;
            work[u] += 1;
            add_pai_state(&mut pstate, u, 1);
            let orig_avail_u = tmp_avail[u];
            tmp_avail[u] = (orig_avail_u - 1.0).max(0.0);

            let mut best_machi = 0.0f64;
            let mut best_score = 0.0f64;
            let mut best_key = -1.0f64;
            let rep_rem_d = (raw_draws_left / 2).max(1);
            let rep_rem_n = (remaining_wall - (raw_draws_left / 2) as f64).max(1.0);

            for d2 in 0..34 {
                if work[d2] == 0 {
                    continue;
                }
                work[d2] -= 1;
                add_pai_state(&mut pstate, d2, -1);
                let s2 = pstate.get_shanten(n_naki);
                if s2 == 0 {
                    let (m2, sc2, furiten2) = eval_tenpai_13(
                        wrapper,
                        &mut work,
                        &mut pstate,
                        &tmp_avail,
                        rep_rem_n,
                        n_naki,
                        is_solo,
                        assume_riichi,
                        agari_ctx,
                    );
                    if m2 > 0.0 {
                        let p2 = prob_draw_any_f64(rep_rem_n, rep_rem_d, m2);
                        let mut key2 = p2 * sc2;
                        if furiten2 {
                            key2 *= config.furiten_penalty;
                        }
                        if key2 > best_key {
                            best_key = key2;
                            best_machi = m2;
                            best_score = if furiten2 {
                                sc2 * config.furiten_penalty
                            } else {
                                sc2
                            };
                        }
                    }
                }
                work[d2] += 1;
                add_pai_state(&mut pstate, d2, 1);
            }

            if best_machi > 0.0 && best_score > 0.0 {
                let mut u_win_prob = 0.0f64;
                for (t, &pf) in p_first.iter().enumerate().take(max_t).skip(1) {
                    if pf <= 0.0 {
                        continue;
                    }
                    let rem_n = (remaining_wall - t as f64).max(0.0);
                    let rem_d = raw_draws_left.saturating_sub(t);
                    u_win_prob += pf * prob_draw_any_f64(rem_n, rem_d, best_machi);
                }
                ev_total += u_left * inv_u * u_win_prob * best_score;
            }

            tmp_avail[u] = orig_avail_u;
            work[u] -= 1;
            add_pai_state(&mut pstate, u, -1);
        }

        work[d] += 1;
        add_pai_state(&mut pstate, d, 1);

        if ev_total > 0.0 {
            any_positive = true;
        }
        results.push((d, ev_total));
    }

    if any_positive {
        Some(results)
    } else {
        None
    }
}

struct StandardSearch<'a> {
    wrapper: &'a AIStateWrapper<'a>,
    completed: &'a mut Vec<CompletedCandidate>,
    agari_ctx: &'a AgariContext,
    prob_cache: &'a mut ProbCache,
    cand_mentsu: &'a [CompactMentsu],
    max_remain: &'a [u8; 34],
    avail_f64: &'a [f64; 34],
    hand_14: &'a [u8; 34],
    remaining_wall_f64: f64,
    draws_left: usize,
    max_need: usize,
    is_solo: bool,
    config: &'a EvalConfig,
}

#[allow(clippy::too_many_arguments)]
fn search_standard_rec(
    sc: &mut StandardSearch,
    chosen: &mut [CompactMentsu; 5],
    cur_counts: &mut [u8; 34],
    depth: usize,
    needed_groups: usize,
    start_idx: usize,
    diff: usize,
) {
    if depth == needed_groups {
        // 雀頭を選択（手牌に1枚以上ある牌のみ）
        for head in 0..34 {
            let h_have = sc.hand_14[head];
            if h_have == 0 {
                continue;
            }
            let new_c = cur_counts[head] + 2;
            if new_c > 4 {
                continue;
            }
            let old_need = cur_counts[head].saturating_sub(h_have);
            let new_need = new_c.saturating_sub(h_have);
            let head_diff = diff + (new_need - old_need) as usize;
            if head_diff > sc.max_need
                || new_need > sc.max_remain[head]
                || (new_need > 0 && sc.avail_f64[head] <= 0.0)
            {
                continue;
            }

            cur_counts[head] = new_c;
            chosen[depth] = CompactMentsu::atama(head as u8);

            eval_completed_hand(sc, &chosen[..=depth], cur_counts, head_diff);

            cur_counts[head] -= 2;
        }
        return;
    }

    let len = sc.cand_mentsu.len();
    for i in start_idx..len {
        let m = sc.cand_mentsu[i];
        let p = m.first as usize;
        if m.kind == CompactMentsu::KOUTSU {
            let new_c = cur_counts[p] + 3;
            if new_c > 4 {
                continue;
            }
            let h = sc.hand_14[p];
            let old_need = cur_counts[p].saturating_sub(h);
            let new_need = new_c.saturating_sub(h);
            if new_need > sc.max_remain[p] || (new_need > 0 && sc.avail_f64[p] <= 0.0) {
                continue;
            }
            let next_diff = diff + (new_need - old_need) as usize;
            if next_diff > sc.max_need {
                continue;
            }
            cur_counts[p] = new_c;
            chosen[depth] = m;
            // 刻子は同じ牌を2回選べないため i + 1 から探索
            search_standard_rec(
                sc,
                chosen,
                cur_counts,
                depth + 1,
                needed_groups,
                i + 1,
                next_diff,
            );
            cur_counts[p] -= 3;
        } else {
            // 順子
            let p1 = p + 1;
            let p2 = p + 2;
            let nc0 = cur_counts[p] + 1;
            let nc1 = cur_counts[p1] + 1;
            let nc2 = cur_counts[p2] + 1;
            if nc0 > 4 || nc1 > 4 || nc2 > 4 {
                continue;
            }
            let h0 = sc.hand_14[p];
            let h1 = sc.hand_14[p1];
            let h2 = sc.hand_14[p2];
            let nd0 = nc0.saturating_sub(h0);
            let nd1 = nc1.saturating_sub(h1);
            let nd2 = nc2.saturating_sub(h2);
            if nd0 > sc.max_remain[p]
                || nd1 > sc.max_remain[p1]
                || nd2 > sc.max_remain[p2]
                || (nd0 > 0 && sc.avail_f64[p] <= 0.0)
                || (nd1 > 0 && sc.avail_f64[p1] <= 0.0)
                || (nd2 > 0 && sc.avail_f64[p2] <= 0.0)
            {
                continue;
            }
            let added = (nd0 - cur_counts[p].saturating_sub(h0)) as usize
                + (nd1 - cur_counts[p1].saturating_sub(h1)) as usize
                + (nd2 - cur_counts[p2].saturating_sub(h2)) as usize;
            let next_diff = diff + added;
            if next_diff > sc.max_need {
                continue;
            }
            cur_counts[p] = nc0;
            cur_counts[p1] = nc1;
            cur_counts[p2] = nc2;
            chosen[depth] = m;
            // 順子は同じ順子を複数選べるため i から探索
            search_standard_rec(
                sc,
                chosen,
                cur_counts,
                depth + 1,
                needed_groups,
                i,
                next_diff,
            );
            cur_counts[p] -= 1;
            cur_counts[p1] -= 1;
            cur_counts[p2] -= 1;
        }
    }
}

/// 完成した4面子1雀頭の期待値を計算し、候補リストに追加する。
#[inline]
fn eval_completed_hand(
    sc: &mut StandardSearch,
    mentsu: &[CompactMentsu],
    cur_counts: &[u8; 34],
    total_diff: usize,
) {
    if total_diff == 0 {
        return;
    }

    // 不足牌を抽出
    let mut items = [(0u8, 0.0f64); 8];
    let mut items_u8 = [(0u8, 0u8); 8];
    let mut tiles = [0u8; 8];
    let mut item_len = 0usize;
    let mut is_furiten = false;

    for m in mentsu {
        let p = m.first as usize;
        match m.kind {
            CompactMentsu::ATAMA | CompactMentsu::KOUTSU => {
                if cur_counts[p] > sc.hand_14[p] && !tiles[..item_len].contains(&(p as u8)) {
                    let n = cur_counts[p] - sc.hand_14[p];
                    if item_len < 8 {
                        tiles[item_len] = p as u8;
                        items[item_len] = (n, sc.avail_f64[p]);
                        items_u8[item_len] = (n, sc.max_remain[p]);
                        item_len += 1;
                        if !sc.is_solo && sc.wrapper.discarded[p] {
                            is_furiten = true;
                        }
                    }
                }
            }
            _ => {
                for off in 0..3 {
                    let tp = p + off;
                    if cur_counts[tp] > sc.hand_14[tp] && !tiles[..item_len].contains(&(tp as u8)) {
                        let n = cur_counts[tp] - sc.hand_14[tp];
                        if item_len < 8 {
                            tiles[item_len] = tp as u8;
                            items[item_len] = (n, sc.avail_f64[tp]);
                            items_u8[item_len] = (n, sc.max_remain[tp]);
                            item_len += 1;
                            if !sc.is_solo && sc.wrapper.discarded[tp] {
                                is_furiten = true;
                            }
                        }
                    }
                }
            }
        }
    }

    if item_len == 0 {
        return;
    }

    let prob = sc.prob_cache.calc_all_drawn_prob_f64(
        sc.remaining_wall_f64,
        sc.draws_left,
        &items[..item_len],
    );
    if prob <= sc.config.min_prob {
        return;
    }

    // 各不足牌を和了牌としたときの点数を加重平均（一人打ちはツモ和了のみ）
    let mut local_ctx = *sc.agari_ctx;
    local_ctx.red_count = local_ctx.red_count_for_hand(cur_counts);
    let mut weighted_score = 0.0;
    let mut weight_sum = 0.0;
    for k in 0..item_len {
        let apai = tiles[k];
        let need_k = items[k].0 as f64;
        let mut best_s = 0.0f64;
        for (midx, m) in mentsu.iter().enumerate() {
            let contains = match m.kind {
                CompactMentsu::ATAMA | CompactMentsu::KOUTSU => m.first == apai,
                _ => apai >= m.first && apai <= m.first + 2,
            };
            if contains {
                let s = score_standard_expected(&local_ctx, mentsu, midx, apai, true, 0.0);
                if s > best_s {
                    best_s = s;
                }
            }
        }
        if best_s > 0.0 {
            weighted_score += need_k * best_s;
            weight_sum += need_k;
        }
    }

    if weight_sum == 0.0 || weighted_score <= 0.0 {
        return;
    }

    let avg_score = weighted_score / (total_diff as f64);
    let mut ev = (sc.config.w_linear * prob + sc.config.w_quad * prob * prob) * avg_score;
    if is_furiten {
        ev *= sc.config.furiten_penalty;
    }

    sc.completed.push(CompletedCandidate {
        target_counts: *cur_counts,
        wait_key: pack_wait_key(&tiles[..item_len], &items_u8[..item_len]),
        ev,
        diff: total_diff.min(255) as u8,
    });
}

#[allow(clippy::too_many_arguments)]
fn search_chiitoi(
    wrapper: &AIStateWrapper,
    completed: &mut Vec<CompletedCandidate>,
    agari_ctx: &AgariContext,
    prob_cache: &mut ProbCache,
    max_remain: &[u8; 34],
    avail_f64: &[f64; 34],
    hand_14: &[u8; 34],
    remaining_wall: f64,
    draws_left: usize,
    max_need: usize,
    is_solo: bool,
    config: &EvalConfig,
) {
    let mut pair_candidates = [0u8; 34];
    let mut cand_len = 0usize;
    for i in 0..34 {
        if hand_14[i] >= 1 && hand_14[i] + max_remain[i] >= 2 {
            if hand_14[i] == 1 && avail_f64[i] <= 0.0 {
                continue;
            }
            pair_candidates[cand_len] = i as u8;
            cand_len += 1;
        }
    }
    if cand_len < 7 {
        return;
    }

    let mut chosen_pairs = [0u8; 7];
    search_chiitoi_rec(
        wrapper,
        completed,
        agari_ctx,
        prob_cache,
        max_remain,
        avail_f64,
        hand_14,
        &pair_candidates[..cand_len],
        &mut chosen_pairs,
        0,
        0,
        0,
        remaining_wall,
        draws_left,
        max_need,
        is_solo,
        config,
    );
}

#[allow(clippy::too_many_arguments)]
fn search_chiitoi_rec(
    wrapper: &AIStateWrapper,
    completed: &mut Vec<CompletedCandidate>,
    agari_ctx: &AgariContext,
    prob_cache: &mut ProbCache,
    max_remain: &[u8; 34],
    avail_f64: &[f64; 34],
    hand_14: &[u8; 34],
    cands: &[u8],
    chosen: &mut [u8; 7],
    depth: usize,
    start_idx: usize,
    diff: usize,
    remaining_wall: f64,
    draws_left: usize,
    max_need: usize,
    is_solo: bool,
    config: &EvalConfig,
) {
    if depth == 7 {
        if diff == 0 {
            return;
        }
        let mut items = [(0u8, 0.0f64); 7];
        let mut items_u8 = [(0u8, 0u8); 7];
        let mut tiles = [0u8; 7];
        let mut item_len = 0usize;
        let mut is_furiten = false;
        let mut target = [0u8; 34];
        for &p in chosen.iter() {
            let pu = p as usize;
            target[pu] = 2;
            if hand_14[pu] < 2 {
                let need = 2 - hand_14[pu];
                tiles[item_len] = p;
                items[item_len] = (need, avail_f64[pu]);
                items_u8[item_len] = (need, max_remain[pu]);
                item_len += 1;
                if !is_solo && wrapper.discarded[pu] {
                    is_furiten = true;
                }
            }
        }
        let prob =
            prob_cache.calc_all_drawn_prob_f64(remaining_wall, draws_left, &items[..item_len]);
        if prob <= config.min_prob {
            return;
        }
        let mut local_ctx = *agari_ctx;
        local_ctx.red_count = local_ctx.red_count_for_hand(&target);
        let s = score_chiitoi_expected(&local_ctx, chosen, true, 0.0);
        if s <= 0.0 {
            return;
        }
        let mut ev = (config.w_linear * prob + config.w_quad * prob * prob) * s;
        if is_furiten {
            ev *= config.furiten_penalty;
        }
        completed.push(CompletedCandidate {
            target_counts: target,
            wait_key: pack_wait_key(&tiles[..item_len], &items_u8[..item_len]),
            ev,
            diff: diff.min(255) as u8,
        });
        return;
    }

    let remain_needed = 7 - depth;
    if cands.len() < start_idx + remain_needed {
        return;
    }
    let limit = cands.len() - remain_needed + 1;
    for i in start_idx..limit {
        let p = cands[i];
        let add = 2u8.saturating_sub(hand_14[p as usize]) as usize;
        if diff + add > max_need {
            continue;
        }
        chosen[depth] = p;
        search_chiitoi_rec(
            wrapper,
            completed,
            agari_ctx,
            prob_cache,
            max_remain,
            avail_f64,
            hand_14,
            cands,
            chosen,
            depth + 1,
            i + 1,
            diff + add,
            remaining_wall,
            draws_left,
            max_need,
            is_solo,
            config,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn search_kokushi(
    wrapper: &AIStateWrapper,
    completed: &mut Vec<CompletedCandidate>,
    agari_ctx: &AgariContext,
    prob_cache: &mut ProbCache,
    max_remain: &[u8; 34],
    avail_f64: &[f64; 34],
    hand_14: &[u8; 34],
    remaining_wall: f64,
    draws_left: usize,
    max_need: usize,
    is_solo: bool,
    config: &EvalConfig,
) {
    let mut base_missing = 0usize;
    let mut has_pair = false;
    for &y in &YAOCHUU_TILES {
        if hand_14[y] == 0 {
            if max_remain[y] == 0 || avail_f64[y] <= 0.0 {
                return;
            }
            base_missing += 1;
        } else if hand_14[y] >= 2 {
            has_pair = true;
        }
    }
    let total_diff = base_missing + usize::from(!has_pair);
    if total_diff == 0 || total_diff > max_need {
        return;
    }

    let mut base_target = [0u8; 34];
    for &y in &YAOCHUU_TILES {
        base_target[y] = 1;
    }

    if has_pair {
        let mut items = [(0u8, 0.0f64); 8];
        let mut items_u8 = [(0u8, 0u8); 8];
        let mut tiles = [0u8; 8];
        let mut item_len = 0usize;
        let mut is_furiten = false;
        for &y in &YAOCHUU_TILES {
            if hand_14[y] == 0 {
                if item_len < 8 {
                    tiles[item_len] = y as u8;
                    items[item_len] = (1, avail_f64[y]);
                    items_u8[item_len] = (1, max_remain[y]);
                    item_len += 1;
                    if !is_solo && wrapper.discarded[y] {
                        is_furiten = true;
                    }
                } else {
                    return;
                }
            }
        }
        let prob =
            prob_cache.calc_all_drawn_prob_f64(remaining_wall, draws_left, &items[..item_len]);
        if prob <= config.min_prob {
            return;
        }
        let s = score_kokushi(agari_ctx, false) as f64;
        let mut ev = (config.w_linear * prob + config.w_quad * prob * prob) * s;
        if is_furiten {
            ev *= config.furiten_penalty;
        }
        let wait_key = pack_wait_key(&tiles[..item_len], &items_u8[..item_len]);
        // 複数対子がある場合も各14枚完成形（雀頭1つだけ）として個別に追加する。
        // wait_key が共通のため、同一打牌候補への重複加算は発生しない。
        for &y in &YAOCHUU_TILES {
            if hand_14[y] >= 2 {
                let mut target = base_target;
                target[y] = 2;
                completed.push(CompletedCandidate {
                    target_counts: target,
                    wait_key,
                    ev,
                    diff: total_diff.min(255) as u8,
                });
            }
        }
    } else if base_missing == 0 {
        let s = score_kokushi(agari_ctx, true) as f64;
        let total_avail: f64 = YAOCHUU_TILES.iter().map(|&y| avail_f64[y]).sum();
        let prob = prob_cache.calc_all_drawn_prob_f64(
            remaining_wall,
            draws_left,
            &[(1, total_avail.min(remaining_wall))],
        );
        let ev = (config.w_linear * prob + config.w_quad * prob * prob) * s;
        completed.push(CompletedCandidate {
            target_counts: base_target,
            wait_key: u64::MAX,
            ev,
            diff: 1,
        });
    }
}

/// 4シャンテン以上・および有効完成形0件時の高速ヒューリスティック評価
fn eval_heuristic(
    wrapper: &AIStateWrapper,
    unique_candidates: &[usize],
    shanten_after: &[i32],
    min_shanten: i32,
    avail_f64: &[f64; 34],
    n_naki: usize,
) -> Vec<(usize, f64)> {
    let gs = wrapper.game_state;
    let teban = gs.teban as usize;
    let bakaze = gs.bakaze as usize;
    let zikaze = gs.get_zikaze(teban) as usize;
    let agari_ctx = AgariContext::from_game_state(gs, teban, false);

    let hand_14 = &wrapper.my_tehai_counts;
    let mut pstate = make_pai_state(hand_14);

    let mut results = Vec::with_capacity(unique_candidates.len());
    for (idx, &pai) in unique_candidates.iter().enumerate() {
        let s = shanten_after[idx];
        if s > min_shanten {
            results.push((pai, -1e9 - s as f64));
            continue;
        }

        // 受け入れ枚数（13枚から1枚ツモってシャンテン数が進む牌の推定残り枚数合計）
        add_pai_state(&mut pstate, pai, -1);
        let mut ukeire = 0.0f64;
        for (t, &left) in avail_f64.iter().enumerate() {
            if left <= 0.0 {
                continue;
            }
            add_pai_state(&mut pstate, t, 1);
            if pstate.get_shanten(n_naki) < min_shanten {
                ukeire += left;
            }
            add_pai_state(&mut pstate, t, -1);
        }
        add_pai_state(&mut pstate, pai, 1);

        // 切る牌の残し価値（低いほど切りやすい）
        let keep_val = tile_keep_value(
            pai,
            hand_14,
            &agari_ctx.dora_table,
            &agari_ctx.red_in_hand,
            bakaze,
            zikaze,
        );
        results.push((pai, ukeire * 10.0 - keep_val));
    }
    results
}

/// 孤立度・ドラ・赤ドラ・役牌・接続性に基づく牌の残し価値（小さいほど不要）
fn tile_keep_value(
    pai: usize,
    hand_14: &[u8; 34],
    dora_table: &[u8; 34],
    red_in_hand: &[u8; 3],
    bakaze: usize,
    zikaze: usize,
) -> f64 {
    let mut val = 0.0;
    // ドラ価値（受け入れ約5枚分までは温存）
    val += dora_table[pai] as f64 * 50.0;
    // 赤ドラ価値
    if (pai == 4 && red_in_hand[0] > 0)
        || (pai == 13 && red_in_hand[1] > 0)
        || (pai == 22 && red_in_hand[2] > 0)
    {
        val += 50.0;
    }
    // 対子・刻子価値
    if hand_14[pai] >= 2 {
        val += 20.0;
    }
    if hand_14[pai] >= 3 {
        val += 25.0;
    }

    if pai >= 27 {
        let zi = pai - 27;
        let is_bakaze = zi == bakaze;
        let is_zikaze = zi == zikaze;
        if is_bakaze && is_zikaze {
            val += 30.0;
        } else if is_bakaze || is_zikaze || pai >= 31 {
            val += 18.0;
        }
        return val;
    }

    // 数牌の中心度（4/5/6 > 3/7 > 2/8 > 1/9）
    let suit = pai / 9;
    let rank = pai % 9;
    let center = match rank {
        0 | 8 => 1.0,
        1 | 7 => 4.0,
        2 | 6 => 7.0,
        _ => 9.0,
    };
    val += center;

    // ドラ周辺
    let start = suit * 9;
    let end = start + 9;
    for (d, &dora_c) in dora_table.iter().enumerate().take(end).skip(start) {
        if dora_c > 0 {
            let dist = (pai as isize - d as isize).abs();
            if dist == 1 {
                val += dora_c as f64 * 12.0;
            } else if dist == 2 {
                val += dora_c as f64 * 5.0;
            }
        }
    }

    // 同色近傍の接続
    for d in 1..=2usize {
        if rank >= d && hand_14[pai - d] > 0 {
            val += if d == 1 { 10.0 } else { 5.0 };
        }
        if rank + d < 9 && hand_14[pai + d] > 0 {
            val += if d == 1 { 10.0 } else { 5.0 };
        }
    }

    val
}

#[inline]
fn make_pai_state(counts: &[u8; 34]) -> PaiState {
    let mut ps = PaiState::default();
    for (i, &c) in counts.iter().enumerate() {
        match i {
            0..=8 => ps.hai_count_m[i] = c as i32,
            9..=17 => ps.hai_count_p[i - 9] = c as i32,
            18..=26 => ps.hai_count_s[i - 18] = c as i32,
            27..=33 => ps.hai_count_z[i - 27] = c as i32,
            _ => {}
        }
    }
    ps
}

#[inline]
fn add_pai_state(ps: &mut PaiState, pai: usize, delta: i32) {
    match pai {
        0..=8 => ps.hai_count_m[pai] += delta,
        9..=17 => ps.hai_count_p[pai - 9] += delta,
        18..=26 => ps.hai_count_s[pai - 18] += delta,
        27..=33 => ps.hai_count_z[pai - 27] += delta,
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mahjong_core::mahjong_generated::open_mahjong::{
        GameStateT, MentsuFlag, MentsuPai, MentsuT, MentsuType, PlayerT, RuleT,
    };

    fn make_wrapper(
        gs: &GameStateT,
        my_tehai_counts: [u8; 34],
        remain_counts: [u8; 34],
        nokorihai: [f64; 34],
    ) -> AIStateWrapper<'_> {
        AIStateWrapper {
            game_state: gs,
            discarded: [false; 34],
            visible_counts: [0; 34],
            remain_counts,
            my_tehai_counts,
            kikenhai: [0.0; 34],
            nokorihai,
        }
    }

    #[test]
    fn kokushi_multiple_pairs_emit_valid_14_tile_targets() {
        let gs = GameStateT {
            players: [
                PlayerT::default(),
                PlayerT::default(),
                PlayerT::default(),
                PlayerT::default(),
            ],
            player_len: 1,
            rule: RuleT::standard(),
            ..Default::default()
        };
        // 么九牌11種 + 1m対子 + 9m対子 + 1p(欠け: 9p, 1s)
        let mut hand = [0u8; 34];
        for &y in &[0, 8, 9, 17, 26, 27, 28, 29, 30, 31, 32] {
            hand[y] = 1;
        }
        hand[0] = 2;
        hand[8] = 2;
        hand[18] = 1; // 1s
                      // 合計14枚、欠け牌は 33(中) 1種で、対子は 1m(0) と 9m(8) の2組
        let remain = [2u8; 34];
        let nokori = [2.0f64; 34];
        let wrapper = make_wrapper(&gs, hand, remain, nokori);
        let ctx = AgariContext::from_game_state(&gs, 0, true);
        let mut prob_cache = ProbCache::default();
        let mut completed = Vec::new();
        search_kokushi(
            &wrapper,
            &mut completed,
            &ctx,
            &mut prob_cache,
            &remain,
            &nokori,
            &hand,
            40.0,
            10,
            3,
            true,
            &EvalConfig::default(),
        );
        assert!(!completed.is_empty());
        for cand in &completed {
            let total: u8 = cand.target_counts.iter().sum();
            assert_eq!(total, 14, "kokushi target must have exactly 14 tiles");
        }
    }

    #[test]
    fn fractional_nokorihai_below_half_is_kept_for_4p() {
        let mut gs = GameStateT {
            players: [
                PlayerT::default(),
                PlayerT::default(),
                PlayerT::default(),
                PlayerT::default(),
            ],
            player_len: 4,
            rule: RuleT::standard(),
            ..Default::default()
        };
        gs.players[0].score = 25000;
        gs.is_non_duplicate = true;
        gs.taku_cursol = 60;
        // 聴牌: 123m 456p 789s 11z 22z + 3z (東・南シャボ待ち)
        let mut hand = [0u8; 34];
        for t in [0, 1, 2, 12, 13, 14, 24, 25, 26] {
            hand[t] = 1;
        }
        hand[27] = 2;
        hand[28] = 2;
        hand[29] = 1;
        let mut remain = [0u8; 34];
        remain[27] = 1;
        remain[28] = 1;
        let mut nokori = [0.0f64; 34];
        nokori[27] = 0.3;
        nokori[28] = 0.2;
        // 他家の残り山
        nokori[0] = 10.0;
        remain[0] = 1;
        let wrapper = make_wrapper(&gs, hand, remain, nokori);
        let candidates = [29usize, 0];
        let scores = evaluate_candidates(&wrapper, &candidates, &EvalConfig::default());
        let west_score = scores.iter().find(|&&(p, _)| p == 29).unwrap().1;
        assert!(
            west_score > 0.0,
            "expected positive score for fractional wait, got {west_score}"
        );
    }

    #[test]
    fn open_hand_excludes_yaku_less_tile_from_machi_total() {
        let mut gs = GameStateT {
            players: [
                PlayerT::default(),
                PlayerT::default(),
                PlayerT::default(),
                PlayerT::default(),
            ],
            player_len: 4,
            rule: RuleT::standard(),
            ..Default::default()
        };
        gs.rule.enable_kuitan = false;
        // 副露 123p
        let mut open = MentsuT {
            mentsu_type: MentsuType::TYPE_SHUNTSU,
            pai_len: 3,
            ..Default::default()
        };
        open.pai_list[0] = MentsuPai::new(9, 0, MentsuFlag::FLAG_NONE).unpack();
        open.pai_list[1] = MentsuPai::new(10, 0, MentsuFlag::FLAG_NONE).unpack();
        open.pai_list[2] = MentsuPai::new(11, 0, MentsuFlag::FLAG_NONE).unpack();
        gs.players[0].mentsu[0] = open;
        gs.players[0].mentsu_len = 1;

        // 門前 123s 456s 23m 55p（1mで三色同順成立、4mは役なし）
        let mut hand_13 = [0u8; 34];
        for t in [18, 19, 20, 21, 22, 23, 1, 2] {
            hand_13[t] = 1;
        }
        hand_13[13] = 2;

        let mut avail = [0.0f64; 34];
        avail[0] = 2.0; // 1m (役あり: 三色同順)
        avail[3] = 4.0; // 4m (役なし)

        let wrapper = make_wrapper(&gs, hand_13, [4; 34], avail);
        let ctx = AgariContext::from_game_state(&gs, 0, false);
        let mut pstate = make_pai_state(&hand_13);
        let (machi, avg_score, _) = eval_tenpai_13(
            &wrapper,
            &mut hand_13,
            &mut pstate,
            &avail,
            30.0,
            1,
            false,
            false,
            &ctx,
        );
        // 4m(4枚)は除外され、1m(2枚)のみカウントされる
        assert!(
            (machi - 2.0).abs() < 1e-9,
            "expected machi_total == 2.0, got {machi}"
        );
        assert!(avg_score > 0.0, "expected positive score for 1m sanshoku");
    }
}
