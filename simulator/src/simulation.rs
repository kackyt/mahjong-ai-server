use crate::{
    statistics::Stats,
    strategy::{self, Ai},
};
use anyhow::Result;
use mahjong_core::{
    mahjong_generated::open_mahjong::{GameStateT, PaiT},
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
    let mut s = GameStateT::default();
    let mut log = PlayLog::new();
    s.create(b"simulator", ais.len() as u32, &mut log);
    s.is_non_duplicate = shared;
    let mut stats = Stats::default();
    let mut repeat = 0;
    loop {
        let dealer = s.oya;
        let ids = wall(seed, s.bakaze, dealer, repeat);
        s.load(&ids);
        s.start(&mut log);
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        // 最上位ビットで牌山と区別し、AIの乱数が山の生成と重ならないようにする。
        rng.set_stream(1 << 63 | (s.bakaze as u64) << 40 | (dealer as u64) << 32 | repeat as u64);
        let (draw, seats) = round(&mut s, &mut log, ais, rng.next_u64(), &mut stats)?;
        if ais.len() == 1 {
            break;
        }
        if s.next_kyoku(&seats, draw) {
            stats.finish_game(&s);
            break;
        }
        repeat = if s.oya == dealer { repeat + 1 } else { 0 };
    }
    Ok(stats)
}

/// 1局を進める。流局かどうかと、和了者（流局時は聴牌者）の席を返す。
fn round(
    s: &mut GameStateT,
    log: &mut PlayLog,
    ais: &[Ai],
    seed: u64,
    stats: &mut Stats,
) -> Result<(bool, Vec<usize>)> {
    let solo = ais.len() == 1;
    let mut turns = [0i64; 4];
    let mut draw_next = true;
    let mut history = Default::default();
    let (draw, seats) = loop {
        let who = s.teban as usize;
        if draw_next {
            if s.remain() == 0 || (solo && turns[0] == 18) {
                break (true, s.nagare(log));
            }
            s.tsumo(log)?;
            turns[who] += 1;
            if s.evaluate_tsumo_agari_score() > 0 {
                stats.win(who, s.tsumo_agari(log)?, turns[who]);
                break (false, vec![who]);
            }
        }
        let index = strategy::choose(
            s,
            ais[who],
            seed.wrapping_add((s.seq as u64) << 16),
            &history,
        )?;
        let (tile, claims) = discard(s, log, index, &mut history)?;
        if solo {
            continue;
        }
        if !claims.is_empty() {
            let wins = s.ron_claims(log, who, &tile, &claims)?;
            let mut winners = Vec::new();
            for (i, a) in wins {
                // ロンは次のツモを迎える巡目での和了と数える。
                stats.win(i, a, turns[i] + 1);
                winners.push(i);
            }
            stats.record_ron(who, &winners);
            break (false, winners);
        }
        draw_next = s.remain() == 0 || !try_call(s, log, &tile)?;
    };
    stats.finish_round(s, draw, &seats);
    Ok((draw, seats))
}

/// 打牌し、捨てた牌とロンできる席を返す。ロンされず条件を満たせば立直する。
fn discard(
    s: &mut GameStateT,
    log: &mut PlayLog,
    index: usize,
    history: &mut [Vec<PaiT>; 4],
) -> Result<(PaiT, Vec<usize>)> {
    let who = s.teban as usize;
    let p = &s.players[who];
    let candidate = p.tehai[..p.tehai_len as usize]
        .get(index)
        .unwrap_or(&p.tsumohai);
    // 宣言牌が通るまでは立直棒を供託しない。ロン判定は他家の手牌と河を参照する。
    let claims: Vec<_> = (0..s.player_len as usize)
        .filter(|&i| {
            i != who
                && s.check_ron(i, candidate).is_some()
                && !s.players[i].furiten_with_extra(&history[i])
        })
        .collect();
    let can_continue = if s.player_len == 1 {
        p.kawahai_len + 1 < 18
    } else {
        s.remain() >= 4
    };
    let riichi = claims.is_empty()
        && can_continue
        && s.validate_riichi_with_extra(index, &history[who]).is_ok();
    // ECSへの書き戻しで21枚目以降が切り捨てられないよう、古い牌を別に保持する。
    let p = &mut s.players[who];
    if p.kawahai_len as usize == p.kawahai.len() {
        history[who].push(p.kawahai[0].clone());
        p.kawahai.rotate_left(1);
        p.kawahai_len -= 1;
    }
    let tile = s.sutehai(log, index, riichi)?;
    Ok((tile, claims))
}

/// 鳴きを試し、成立したら true を返す。
/// ポン優先。鳴いた後に一枚切ってもシャンテンが下がる場合だけ採用する。
fn try_call(s: &mut GameStateT, log: &mut PlayLog, tile: &PaiT) -> Result<bool> {
    let next = s.teban as usize;
    for (i, chii) in [
        (next, false),
        ((next + 1) % 4, false),
        ((next + 2) % 4, false),
        (next, true),
    ] {
        let options = if chii {
            s.check_chii(i, tile)
        } else {
            s.check_pon(i, tile)
        };
        for m in options {
            let mut trial = s.clone();
            trial.operate_fulo(&mut PlayLog::new(), i, m.clone())?;
            if strategy::baseline(&trial).1 < s.players[i].shanten() {
                s.operate_fulo(log, i, m)?;
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[test]
fn solo_limit() {
    let mut s = GameStateT::default();
    let mut log = PlayLog::new();
    s.create(b"test", 1, &mut log);
    s.load(&wall(7, 0, 0, 0));
    s.start(&mut log);
    let mut stats = Stats::default();
    round(&mut s, &mut log, &[Ai::Baseline], 7, &mut stats).unwrap();
    assert_eq!(s.players[0].cursol - 27, 18);
    assert_eq!(stats.draws, 1);
}

#[test]
fn ron_on_declaration_does_not_pay_deposit() {
    let mut s = GameStateT::default();
    let mut log = PlayLog::new();
    s.create(b"test", 4, &mut log);
    for p in s.players.iter_mut().take(2) {
        p.tehai_len = 13;
        for (t, n) in p
            .tehai
            .iter_mut()
            .zip([0, 1, 2, 6, 6, 11, 12, 13, 14, 15, 19, 20, 21])
        {
            t.pai_num = n;
        }
    }
    s.is_non_duplicate = true;
    s.players[0].is_tsumo = true;
    s.players[0].tsumohai.pai_num = 16;
    s.rule.furiten_riichi_type = 1;
    assert!(s.validate_riichi(13).is_ok());
    let mut history = Default::default();
    let (_, claims) = discard(&mut s, &mut log, 13, &mut history).unwrap();
    assert_eq!(claims, vec![1]);
    assert_eq!(s.players[0].score, 25000);
    assert_eq!(s.riichibou, 0);
    assert!(!s.players[0].is_riichi);
}
#[test]
fn long_river_preserves_furiten() {
    let mut s = GameStateT::default();
    let mut log = PlayLog::new();
    s.create(b"test", 4, &mut log);
    s.load(&(0..136).collect::<Vec<_>>());
    s.start(&mut log);
    let p = &mut s.players[0];
    p.kawahai_len = 20;
    p.kawahai[0].pai_num = 16;
    p.is_tsumo = true;
    p.tsumohai.pai_num = 31;
    let mut history = [const { Vec::new() }; 4];
    discard(&mut s, &mut log, 13, &mut history).unwrap();
    let p = &mut s.players[0];
    assert_eq!(p.kawahai[19].pai_num, 31);
    assert_eq!(history[0][0].pai_num, 16);
    for (t, n) in p
        .tehai
        .iter_mut()
        .zip([0, 1, 2, 6, 6, 11, 12, 13, 14, 15, 19, 20, 21])
    {
        t.pai_num = n;
    }
    let tile = PaiT {
        pai_num: 16,
        ..Default::default()
    };
    assert!(s.check_ron(0, &tile).is_some());
    assert!(s.players[0].furiten_with_extra(&history[0]));
}
