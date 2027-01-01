# ブラウザ対局 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans. Steps use checkbox syntax for tracking.

**Goal:** Tauri 不要の四人対局を静的配信する。

**Architecture:** mahjong_core は対局・判定・精算を担う。mahjong_wasm がセッションを所有し、Worker から表示用データだけを Zustand に返す。

**Tech Stack:** Rust, wasm-bindgen, Comlink, Vite, React, Zustand

**Spec:** docs/superpowers/specs/2027-01-01-browser-wasm-design.md

## Global Constraints

席0のみ手動切替、他3席は自動。設定3項目は既定で有効。ネイティブ既定機能を保持。コミットは依頼時のみ。

## Review Focus

1. WASM で時刻と乱数が動く。
2. 不正な立直で点数を失わない。
3. 副露後の打牌・AIが停止しない。
4. リセット後に過去の応答を適用しない。
5. 初期化失敗から再試行できる。

### Task 1: core とビルド
- [x] `cargo check -p mahjong_core --no-default-features --features browser --target wasm32-unknown-unknown` で未定義を確認。
- [x] mahjong_core/Cargo.toml、src/lib.rs、src/play_log.rs で browser とファイル出力を分離。Cargo.toml と ai_wasm/Cargo.toml を mahjong_wasm に改名し src-tauri を除去。
- [x] 同じ check と `cargo test -p mahjong_core` を通す。

### Task 2: Rust セッション
- [x] mahjong_wasm/src/lib.rs のテストで `assert!(game.dispatch(Action::Riichi { index: 99 }).is_err())` と前後状態の一致、固定山でのロン・ポン・見送り、設定差、局遷移、終局を確認。`cargo test -p mahjong_wasm` で未実装を確認。
- [x] `Game::dispatch(&mut self, action: Action) -> Result<Snapshot, String>` と初期化を実装。席0の公開情報と合法手を返し、AI は1操作ずつ進める。wasm-bindgen 境界を JSON にする。
- [x] 同テストと `wasm-pack build mahjong_wasm --target web` を通す。

### Task 3: Worker と画面
- [x] browser-app/src/features/game/store/gameStore.test.ts に旧応答無視、二重操作拒否、再試行を追加。`pnpm test` で失敗を確認。
- [x] browser-app/src/features/game/engine.worker.ts で `init(rules: GameRules): Promise<Snapshot>` と `dispatch(action: Action): Promise<Snapshot>` を公開。store/gameStore.ts、app/pages/GamePage.tsx を非同期化。旧TS処理・AI Worker・Tauri設定を撤去。
- [x] browser-app/package.json、vite.config.ts、README.md を更新。`pnpm test` と `pnpm run build` を通し、静的配信で配牌・打牌・他家進行・自動・次局・リセットを確認する。
