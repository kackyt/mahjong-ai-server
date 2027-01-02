use anyhow::Result;
use simulator::{strategy::Ai, Simulator, Wall};
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn factories_run_per_seat_and_game_and_save_named_results() -> Result<()> {
    let calls = std::sync::Arc::new(AtomicUsize::new(0));
    let mut builder = Simulator::builder().seed(12).games(2).wall(Wall::Shared);
    for name in ["試作A", "同名", "試作B", "同名"] {
        let calls = calls.clone();
        builder = builder.player(name, move || {
            calls.fetch_add(1, Ordering::Relaxed);
            Ai::Mock.create()
        });
    }
    let simulator = builder.build()?;
    assert_eq!(calls.load(Ordering::Relaxed), 0);
    let report = simulator.run()?;
    assert_eq!(calls.load(Ordering::Relaxed), 8);
    let path = std::env::temp_dir().join(format!(
        "sim-result-{}-{}.json",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_nanos()
    ));
    report.save_json(&path)?;
    let text = std::fs::read_to_string(&path)?;
    std::fs::remove_file(path)?;
    assert_eq!(text, report.to_json()?);
    let json: serde_json::Value = serde_json::from_str(&text)?;
    assert_eq!(json["wall"], "shared");
    assert_eq!(json["seed"], 12);
    for (i, name) in ["試作A", "同名", "試作B", "同名"].iter().enumerate() {
        let p = &json["players"][i];
        assert_eq!(p["ai"], *name);
        assert_eq!(p["seat"], i);
        assert_eq!(
            p["ranks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|n| n.as_u64().unwrap())
                .sum::<u64>(),
            2
        );
    }
    Ok(())
}

#[test]
fn solo_matches_cli_and_multiple_runs_start_fresh() -> Result<()> {
    let sim = Ai::Baseline
        .register(Simulator::builder())
        .seed(3)
        .games(2)
        .build()?;
    let cli = std::process::Command::new(env!("CARGO_BIN_EXE_simulator"))
        .args([
            "--mode", "1p", "--seed", "3", "--games", "2", "--ai", "baseline",
        ])
        .output()?;
    assert!(cli.status.success());
    for threads in [1, 4] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()?;
        let report = pool.install(|| sim.run())?;
        assert_eq!(report.to_json()?.as_bytes(), cli.stdout);
        assert_eq!(report.as_json()["rounds"], 2);
        assert!(report.as_json()["players"][0]
            .get("rejected_actions")
            .is_none());
    }
    assert!(sim.run_rotated().is_err());
    Ok(())
}

#[test]
fn invalid_settings_fail_before_execution() {
    let one = || Simulator::builder().player("a", || Ai::Baseline.create());
    assert!(Simulator::builder().build().is_err());
    assert!(Ai::Mock.register(Simulator::builder()).build().is_err());
    assert!(one().player("b", || Ai::Baseline.create()).build().is_err());
    assert!(one().games(0).build().is_err());
    assert!(one().games(2).seed(u64::MAX).build().is_err());
    assert!(one().wall(Wall::Shared).build().is_err());
    assert!(Simulator::builder()
        .player(" ", || Ai::Baseline.create())
        .build()
        .is_err());
}

#[test]
fn failure_identifies_factory_seat_and_seed() -> Result<()> {
    let sim = Simulator::builder()
        .seed(42)
        .try_player("試作", || anyhow::bail!("初期化失敗"))
        .build()?;
    let error = format!("{:#}", sim.run().unwrap_err());
    for part in ["seed=42", "席=0", "試作", "初期化失敗"] {
        assert!(error.contains(part), "{error}");
    }
    Ok(())
}

#[test]
fn rotation_preserves_seed_and_moves_each_player_once() -> Result<()> {
    let mut builder = Simulator::builder().seed(7);
    for name in ["a", "b", "c", "d"] {
        builder = builder.player(name, || Ai::Mock.create());
    }
    let reports = builder.build()?.run_rotated()?;
    assert_eq!(reports.len(), 4);
    for (i, r) in reports.iter().enumerate() {
        assert_eq!(r.as_json()["players"][i]["ai"], "a");
        assert_eq!(r.as_json()["seed"], 7);
        assert_eq!(r.as_json()["rounds"], reports[0].as_json()["rounds"]);
    }
    Ok(())
}
