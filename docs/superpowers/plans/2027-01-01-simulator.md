# 固定シード対局 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** #20の一人打ち・四人打ちを同一条件で反復比較する。

**Architecture:** simulator が山と対局進行を管理し、mahjong_core でルールを処理する。Type4の乱数は山から分離し、対局ごとの整数集計を統合する。

**Tech Stack:** Rust、clap、rand_chacha、Rayon、serde_json

**Spec:** [設計](../specs/2027-01-01-simulator-design.md)

## Global Constraints

既存CLIとAI呼び出しを維持。生成コードは変更しない。開始seedからN件、1pは最大18巡、4pは東南戦。コミットは依頼時のみ。

## Review Focus

- 並列度変更でもType4の打牌は一致する。
- 連荘回数の差は次の親の山に影響しない。
- ポン・チー直後に山を消費しない。
- 和了なし・流局なしでも分母ゼロを処理する。
- seed範囲のオーバーフローは実行前に拒否する。

### Task 1: 乱数と打牌

**Files:** simulator/src/{simulation,strategy}.rs、simulator/src/main.rs、mahjong_ai/src/{evaluator,state,strategy/mj0}.rs、両クレートのCargo.toml

**Interfaces:** `wall(seed:u64, wind:u32, dealer:u32, repeat:u32) -> Vec<u32>`、`choose(state:&GameStateT, ai:Ai, seed:u64) -> anyhow::Result<usize>`（打牌位置）。

- [ ] 両クレートにテストを追加。`assert_eq!(run_with_threads(1), run_with_threads(4))` で同一局面の評価値と打牌を比較。`assert_ne!(wall(0,0,0,0),wall(0,0,0,1))` と親交代時の一致、136枚の一意性を検証。
- [ ] `cargo test --release -p mahjong_ai -p simulator` で新API未定義を確認。
- [ ] ChaCha8のストリームを局・用途で区別。Type4にシード付き入口を追加し、MJ0試行ごとの乱数と集計順を固定。baselineはツモ込みの打牌後シャンテン最小、同点は先頭。副露直後はツモ牌を含めない。
- [ ] 同コマンドで全件成功を確認。

### Task 2: 対局進行と統計

**Files:** simulator/src/{single,four_player,statistics}.rs、simulator/src/main.rs（モジュール登録）。テストは各モジュール内。

**Interfaces:** Task 1のwallとchooseを使用。`single::play(seed:u64, ai:Ai)` と `four_player::play(seed:u64, players:[Ai;4])` は `anyhow::Result<Stats>` を返す。

- [ ] 固定山で `assert_eq!(draws,18)`、東の打牌を西がポンした後と南がチーした後に `assert_eq!(state.remain(),before)`、次のツモはそれぞれ北・西で、鳴きなしと各席の第Nツモの牌ID列が一致することを確認。mahjong_core/src/game_process.rs のstartで席別の開始位置をSTART_OF_YAMAに統一し、配牌後の残り70枚、全席の牌ID重複なし、個別山の境界をテスト。4pの既定は席別固定、--wall sharedで共有山を選択。親交代後は連荘あり・なしで山を比較。複数ロンは `assert_eq!(deal_ins,1)`、空集計は `assert_eq!(rate(0,0),0.0)`。
- [ ] `cargo test --release -p simulator` で未実装の失敗を確認。
- [ ] 1pは18回目の和了判定後に打牌して流局。4pは東南戦設定でロン優先、ポン、チーの順に解決し、シャンテンが改善する鳴きを採用。合法なら即リーチ。精算と親交代はcoreのron_claims、tsumo_agari、nagare、next_kyokuを使用。終局前後の点差と役を記録する。
- [ ] 席ごとに整数累計を保持。役の割合は和了数、流局聴牌は流局数、順位は半荘数で割る。同点は起家からの順。分母ゼロは0。
- [ ] 同コマンドで成功を確認。

### Task 3: CLIと比較出力

**Files:** simulator/src/{main,simulation,output}.rs、simulator/tests/cli.rs、simulator/README.md

**Interfaces:** Task 2のplayを連続seedで実行。`run(args:&Command) -> anyhow::Result<()>` で表示と保存を行う。

- [ ] CLIテストで `assert_eq!(json_one_thread,json_four_threads)`、`assert_eq!(report["games"],2)`、`assert!(!overflow.success())`。0件・AI名不正・席数不正も拒否。旧CLIは既存テストを維持。
- [ ] `cargo test --release -p simulator --test cli` で新引数の失敗を確認。
- [ ] `--mode 1p|4p --seed 0 --games N --ai type4 --players type4,baseline,baseline,baseline --output result.json` をモード別に検証。モードなしは旧処理。seed最終値はchecked_addで確認。Rayonで対局を並列化し、役の出力順を固定。READMEに実行例・分母・鳴きの影響を明記。
- [ ] `cargo test --release -p simulator -p mahjong_ai -p mahjong_core` が成功し、両モードの実行例がJSONを出すことを確認。リリース版で所要時間を測り報告する。
