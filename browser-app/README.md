# OpenMahjong ブラウザ版

Node.js 22.12 以上、pnpm 10.19.0、Rust stable、wasm-pack が必要です。初回は `rustup target add wasm32-unknown-unknown` と `cargo install wasm-pack --locked` を実行します。

リポジトリのルートから:

```sh
cd browser-app
pnpm install --frozen-lockfile
pnpm dev
```

`pnpm dev` と `pnpm build` は先に `pnpm wasm` を実行し、隣の `mahjong_wasm/pkg` に JS・型定義・WASM を生成します。Rust を変更したら再生成してページを再読み込みしてください。単独の `pnpm typecheck` も初回は `pnpm wasm` の後で実行します。

```sh
pnpm test
pnpm build
pnpm preview
```

本番は `dist/` をサイトのルートで静的配信します。`.wasm` は `application/wasm` として配信してください。対局画面は `/#/game` です。Tauri や対局用サーバーは不要です。

席0が自分、他の3席はAIです。牌を選んで打牌し、立直は宣言後に捨て牌を選びます。自動打牌を有効にすると自分もAIが操作します。ルール変更の適用とリセットは新規対局になります。ページを離れると対局は破棄されます。

React と Zustand は表示と操作を担当し、Comlink 経由で専用 Worker に操作を送ります。Worker 内の `mahjong_wasm` が `mahjong_core` で対局を進め、表示用データのみを返します。Rust の検証は `cargo test -p mahjong_wasm -p mahjong_core` です。
