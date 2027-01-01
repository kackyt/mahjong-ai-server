# はじめに

このプロジェクトは麻雀AIおよび4人うち麻雀アプリを実現するためのプロジェクトです。
Rustを使用して開発します。


# 技術スタック

- Rust
- cargo
- anyhow
- flatbuffers
- iced

# ディレクトリ構成

- app (icedを使ったネイティブアプリ)
- browser-app (React + Comlink + Web Worker のブラウザアプリ)
- ai_bridge (まうじゃんプラグイン実装)
- ai_dll (ai dll作成基盤)
- mahjong_wasm (ブラウザ用の Rust 対局エンジン)
- fbs (flatbuffers 定義ファイル)
- game_lib (mahjong_coreとdllのbridge)
- mahjong_ai (AIロジック本体)
- mahjong_core (麻雀ゲーム進行基盤)
- proc_macros (マクロ)
- sample (自動うちサンプル)
- server (コマンドベースcliサンプル)


# コーディング規約

- `cargo clippy --all-targets --all-features -- -D warnings` がエラーなく通ること
- `cargo fmt --all -- --check` がエラーなく通ること
- `cargo test` が正常に動作すること
- エラーハンドリングを適切に行うこと
- mahjong_coreのG_STATEをsingle source of truthにすること。他のモジュールやアプリケーションなどで重複したStateを持たないようにする。
- appのstructの変数はViewModelであり、mahjong_coreのG_STATE(Model)からViewを表現するための写像である。このViewModelはコマンドが実行されたときにModelを更新したのちにViewModelを更新し、Viewを再描画する。Viewのレンダリング時(view)ではViewModelおよび、Modelの更新は決して行わないこと。

# 技術スタック

- React 19
- TypeScript
- Vite
- Zustand
- Panda CSS (Zero-Runtime CSS-in-JS)
- React Router
- MUI base
- biome (formatter and linter)
- bun

# コード規約

- appにアプリケーションのもとになるページコンポーネントを配置する。
- featuresは機能で区切られたモジュールであり、必要に応じてhooksやcomponentsを配置する。
- 2つ以上のfeaturesで共通で使われるようなhooksやcomponentsはルートに配置することを検討する
- featuresからfeaturesへの依存は持って良い。
- features --> app の依存関係を持つ。逆の向きは避ける。
- componentsにはプレゼンテーションコンポーネントのみを配置する。グローバルなstoreを利用しない。
- biomeを使用してコードをフォーマットする
- biomeを使用してコードをチェックする
- functional componentを使用する
- interfaceではなくtypeを使用する
- ビジネスロジックはhooksを使って公開する
- コンポーネントはディレクトリをわけて、index.tsxを配置する。またコンポーネントのスタイルはPanda CSSを使用して定義する。
- inline styleは避ける
- コードをコミットするときは必ずlint, format, typecheck, testを実行してpassすることを確認する

# ディレクトリ構成

※ ディレクトリの戦略は [bullet react](https://github.com/alan2207/bulletproof-react/blob/master/docs/project-structure.md) を参考にしている

- docs
  - specification.md (仕様書)
- public
  - images
- src
  - components (presentational components)
  - hooks (global custom hooks)
  - app (page components)
    - title
    - single_player
  - features (feature modules)
    - ...
      - hooks
      - components
      - types
  - store (zustand store)
  - theme (panda css theme)
  - types (typescript types)
  - utils (utility functions)

# コマンド

## lint

```sh
bun lint
```

## format

```sh
bun format
```

## typecheck

```sh
bun typecheck
```

## dev server

```sh
bun dev
```

## test

```sh
bun test
```
