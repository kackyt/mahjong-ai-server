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
fn mixed_seats_are_independent_and_repeatable() {
    for wall in ["duplicate", "shared"] {
        let args = [
            "--mode",
            "4p",
            "--players",
            "mock,baseline,mock,baseline",
            "--games",
            "2",
            "--wall",
            wall,
        ];
        let a = run(&args, "1");
        assert!(a.status.success(), "{}", String::from_utf8_lossy(&a.stderr));
        assert_eq!(a.stdout, run(&args, "4").stdout);
        let d: serde_json::Value = serde_json::from_slice(&a.stdout).unwrap();
        for i in [0, 2] {
            let p = &d["players"][i];
            assert_eq!(p["ai"], "mock");
            assert_eq!(p["riichi_rate"], 0.0);
            assert_eq!(p["call_rate"], 0.0);
            assert_eq!(p["rejected_actions"]["ron"], 0);
        }
    }
    assert!(run(&["--mode", "4p", "--ai", "mock"], "1").status.success());
    assert!(!run(&["--mode", "1p", "--ai", "mock"], "1").status.success());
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
