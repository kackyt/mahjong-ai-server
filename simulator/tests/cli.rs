use std::process::Command;
fn run(args: &[&str], threads: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_simulator"))
        .args(args)
        .env("RAYON_NUM_THREADS", threads)
        .output()
        .unwrap()
}
#[test]
fn repeatable() {
    for args in [
        ["--mode", "1p", "--games", "2", "--ai", "baseline"],
        [
            "--mode",
            "4p",
            "--games",
            "2",
            "--players",
            "baseline,baseline,baseline,baseline",
        ],
    ] {
        let a = run(&args, "1");
        assert!(a.status.success(), "{}", String::from_utf8_lossy(&a.stderr));
        let b = run(&args, "4");
        assert_eq!(a.stdout, b.stdout);
        let report: serde_json::Value = serde_json::from_slice(&a.stdout).unwrap();
        assert_eq!(report["games"], 2);
        if args[1] == "4p" {
            for p in report["players"].as_array().unwrap() {
                assert_eq!(
                    p["ranks"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|v| v.as_u64().unwrap())
                        .sum::<u64>(),
                    2
                );
            }
        } else {
            assert_eq!(report["rounds"], 2);
        }
    }
}
#[test]
fn rejects_bad_input() {
    for args in [
        vec![
            "--mode",
            "1p",
            "--seed",
            "18446744073709551615",
            "--games",
            "2",
        ],
        vec!["--mode", "1p", "--games", "0"],
        vec!["--mode", "4p", "--players", "baseline"],
        vec!["--mode", "1p", "--ai", "bad"],
    ] {
        assert!(!run(&args, "1").status.success());
    }
}
