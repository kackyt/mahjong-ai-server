# Specification: 4-Player Support

## Requirements

### Requirement: 4-Player Game Mode
ブラウザアプリは、従来の1人打ちモードに加え、3名のCPU対戦相手を含めた4人打ちモードをサポートしなければならない。

#### Scenario: Mode Selection
- **WHEN** ユーザーがタイトル画面を表示する
- **THEN** 「1人打ち」と「4人打ち」の選択肢が表示される
- **WHEN** ユーザーが「4人打ち」を選択する
- **THEN** ゲーム画面が4人打ち用のレイアウトで初期化される

### Requirement: 4-Player Layout
4人打ちモードにおいて、UIは麻雀卓を模した十字型のレイアウトを採用し、全プレイヤーの情報を表示しなければならない。

#### Scenario: Layout Arrangement
- **WHEN** ゲーム画面が表示される
- **THEN** 自席（プレイヤー0）が下部に表示される
- **AND** 右・上・左の各スロットに対戦相手（1-3）の情報が表示される
- **AND** 対戦相手の手牌は裏向き（`ura.gif`）で表示される
- **AND** 各プレイヤーの河がそれぞれのスロット内に適切に配置される

### Requirement: AI Automated Progression
4人打ちモードにおいて、CPUの手番は自動的に進行しなければならない。

#### Scenario: AI Thinking Delay
- **WHEN** CPUの手番（Player 1, 2, 3）になる
- **THEN** 500msの待機時間（思考時間）を挿入する
- **AND** 待機時間終了後に自動的に打牌または和了の処理が実行される
- **AND** UIが更新され、次のプレイヤーの手番へ遷移する
