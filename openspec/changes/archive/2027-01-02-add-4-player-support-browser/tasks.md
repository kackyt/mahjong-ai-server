# Tasks: Add 4-Player Support to Browser App

## 1. UI Components Extension

- [ ] 1.1 `Tile/index.tsx` に `isOpponent` プロパティを追加
- [ ] 1.2 `Tile/index.tsx` の `getTileImageName` で `isOpponent` 時の `ura.gif` 返却を実装
- [ ] 1.3 `Hand/index.tsx` に `isOpponent` プロパティを追加し `Tile` に渡す

## 2. Layout Update

- [ ] 2.1 `GameLayout/index.tsx` を 3x3 グリッドの十字配置に更新
- [ ] 2.2 `bottom`, `right`, `top`, `left`, `center` の各スロットを定義

## 3. Page & Logic Update

- [ ] 3.1 `TitlePage.tsx` に 「1人打ち」と「4人打ち」のモード選択ボタンを追加
- [ ] 3.2 `GamePage.tsx` で URL パラメータからモードを判定するロジックを追加
- [ ] 3.3 `GamePage.tsx` で 4人打ちモード時の全プレイヤー配置を実装
- [ ] 3.4 `GamePage.tsx` で AIの手番（Player 1-3）の 500ms ディレイ自動進行を実装

## 4. Verification

- [ ] 4.1 4人打ちモードで全プレイヤーが表示され、CPUが自動で打牌することを確認
- [ ] 4.2 1人打ちモードが従来通り動作することを確認
- [ ] 4.3 AIの思考ディレイが意図した通り（約500ms）であるかを確認
