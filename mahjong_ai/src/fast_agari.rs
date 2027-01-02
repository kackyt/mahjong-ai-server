//! AI探索向けの期待打点計算ラッパー。
//!
//! 純粋な役・符・点数計算と面子分解は `mahjong_core::fast_agari` を利用し、
//! 本モジュールでは AI 固有の裏ドラ・一発期待値モデルのみを提供する。

use mahjong_core::fast_agari::best_agari_value_from_counts;
pub use mahjong_core::fast_agari::{
    eval_chiitoi_han_fu, eval_standard_han_fu, score_chiitoi, score_kokushi, score_standard,
    AgariContext, CompactMentsu,
};

/// 門前リーチ時の裏ドラ・一発期待値を織り込んだ期待和了点を返す。
#[inline]
pub fn calc_expected_score(
    ctx: &AgariContext,
    han: i32,
    fu: i32,
    yakumans: i32,
    ippatsu_prob: f64,
) -> f64 {
    if yakumans > 0 || !ctx.menzen || !(ctx.is_riichi || ctx.assume_riichi) {
        return ctx.calc_score_from_han_fu(han, fu, yakumans) as f64;
    }
    let ura_score = |h: i32| -> f64 {
        0.70 * ctx.calc_score_from_han_fu(h, fu, 0) as f64
            + 0.25 * ctx.calc_score_from_han_fu(h + 1, fu, 0) as f64
            + 0.05 * ctx.calc_score_from_han_fu(h + 2, fu, 0) as f64
    };
    let ip = ippatsu_prob.clamp(0.0, 1.0);
    if ip > 0.0 {
        (1.0 - ip) * ura_score(han) + ip * ura_score(han + 1)
    } else {
        ura_score(han)
    }
}

/// 通常手（4面子1雀頭）の裏ドラ・一発期待値込み和了点を計算する。
#[inline]
pub fn score_standard_expected(
    ctx: &AgariContext,
    mentsu: &[CompactMentsu],
    agari_idx: usize,
    agari_pai: u8,
    is_tsumo: bool,
    ippatsu_prob: f64,
) -> f64 {
    match eval_standard_han_fu(ctx, mentsu, agari_idx, agari_pai, is_tsumo) {
        Some((han, fu, yakumans)) => calc_expected_score(ctx, han, fu, yakumans, ippatsu_prob),
        None => 0.0,
    }
}

/// 七対子の裏ドラ・一発期待値込み和了点を計算する。
#[inline]
pub fn score_chiitoi_expected(
    ctx: &AgariContext,
    pairs: &[u8; 7],
    is_tsumo: bool,
    ippatsu_prob: f64,
) -> f64 {
    match eval_chiitoi_han_fu(ctx, pairs, is_tsumo) {
        Some((han, fu, yakumans)) => calc_expected_score(ctx, han, fu, yakumans, ippatsu_prob),
        None => 0.0,
    }
}

/// 14枚（または副露後の門前枚数）カウント配列からゼロアロケーションで和了分解し、
/// 裏ドラ・一発期待値込みの最大和了点を返す。
pub fn best_agari_score_from_counts(
    ctx: &AgariContext,
    counts: &[u8; 34],
    agari_pai: u8,
    n_naki: usize,
    is_tsumo: bool,
    ippatsu_prob: f64,
) -> f64 {
    best_agari_value_from_counts(ctx, counts, agari_pai, n_naki, is_tsumo, &|c, h, f, y| {
        calc_expected_score(c, h, f, y, ippatsu_prob)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mahjong_core::mahjong_generated::open_mahjong::{GameStateT, PlayerT, RuleT};

    fn make_game_state() -> GameStateT {
        GameStateT {
            players: [
                PlayerT::default(),
                PlayerT::default(),
                PlayerT::default(),
                PlayerT::default(),
            ],
            bakaze: 0,
            oya: 0,
            teban: 0,
            rule: RuleT::standard(),
            ..Default::default()
        }
    }

    #[test]
    fn assume_riichi_enables_yaku_less_hand() {
        let gs = make_game_state();
        let ctx_no_riichi = AgariContext::from_game_state(&gs, 0, false);
        let ctx_riichi = AgariContext::from_game_state(&gs, 0, true);
        let hand = [
            CompactMentsu::shuntsu(0),
            CompactMentsu::shuntsu(10),
            CompactMentsu::shuntsu(20),
            CompactMentsu::shuntsu(21),
            CompactMentsu::atama(8),
        ];
        assert_eq!(score_standard(&ctx_no_riichi, &hand, 0, 1, false), 0);
        assert!(score_standard(&ctx_riichi, &hand, 0, 1, false) >= 1000);
    }

    #[test]
    fn expected_score_includes_uradora_and_ippatsu() {
        let gs = make_game_state();
        let ctx_riichi = AgariContext::from_game_state(&gs, 0, true);
        let base = ctx_riichi.calc_score_from_han_fu(2, 30, 0) as f64;
        let with_ura = calc_expected_score(&ctx_riichi, 2, 30, 0, 0.0);
        let with_ippatsu = calc_expected_score(&ctx_riichi, 2, 30, 0, 0.2);
        assert!(with_ura > base);
        assert!(with_ippatsu > with_ura);
    }
}
