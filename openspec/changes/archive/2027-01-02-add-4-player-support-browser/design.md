# Design: Add 4-Player Support to Browser App

## Context

現状のブラウザアプリは、React + Zustand で構成されており、`GameProcess.ts` がゲームロジックを担当しています。`GamePage.tsx` は現在、`gameState.players[0]` の情報を表示するのみとなっており、他の3名の情報はメモリ上には存在するものの表示されていません。

## Goals / Non-Goals

### Goals
- タイトル画面でのゲームモード（1P vs 4P）選択。
- 他3名の対戦相手の手牌（裏向き）・河・スコアの表示。
- 対局の自動進行（AI思考ディレイ500ms）。
- 十字型の麻雀卓レイアウトの実装。

### Non-Goals
- オンライン対戦機能の追加。
- 詳細なAI思考アルゴリズムの改善（既存の `GameProcess.ts` のロジックを利用）。

## Implementation Details

### 1. UI Components Extension
- **`Tile`**: `isOpponent` boolean プロパティを追加。`true` の場合、`ura.gif` を表示するように `getTileImageName` を修正。
- **`Hand`**: `isOpponent` プロパティを受け取り、内部の `Tile` に伝播させる。
- **`River`**: 各プレイヤーの河を適切に表示。

### 2. GameLayout Update
- `GameLayout/index.tsx` を `grid` レイアウト（3x3 または十字型）に変更。
- `bottom`, `right`, `top`, `left` の 4 つのスロットを用意し、それぞれ `rotate` (0, 270, 180, 90) を適用してコンポーネントを配置。

### 3. Page logic
- `TitlePage.tsx`: モード選択ボタンを2つ配置し、`navigate` 時に `query parameter` (`?mode=solo` / `?mode=vsai`) を付与。
- `GamePage.tsx`:
    - `useLocation` でモードを取得。
    - 4人打ちモードの場合、`GameLayout` の全スロットを埋める。
    - AIの手番（`currentTurn !== 0`）において、`useEffect` 内で `setTimeout` (500ms) を使用して `dahai` または `agari` を実行。

## Risks / Trade-offs

- **Layout Complexity**: 十字型レイアウトは画面サイズ（レスポンシブ）によって手牌が重なったり見切れたりするリスクがある。
- **Sync Issues**: `GameProcess.ts` の同期的なロジックを `setTimeout` で非同期に見せる際、ステートの不整合が起きないよう `Zustand` の `set` タイミングに注意する。
