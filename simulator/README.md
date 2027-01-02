# 固定シードのAI対局

リポジトリのルートで実行する。`--mode` を省略すると従来の単局ログ出力（`--players 1` / `--players 4`、`--pai-list-file`、`--index`、`--log-file`）になる。

```sh
# 一人打ち：seed 0～999、和了または18回目のツモ後の打牌で終了
cargo run --release -p simulator -- --mode 1p --seed 0 --games 1000 --ai baseline --output solo.json

# 四人打ち：起家だけType4、他の3席はbaseline
cargo run --release -p simulator -- --mode 4p --seed 0 --games 1 --players type4,baseline,baseline,baseline --output mixed.json

# 通常の共有山で全員同じAI
cargo run --release -p simulator -- --mode 4p --wall shared --ai baseline --games 100
```

`--seed` は開始値（既定0）、`--games` は局数または半荘数（既定1）。`--ai` は全席共通のAI（既定 `type4`）。`--players` は起家から順に4席を指定する。併用不可。`type4` は既存の探索型AI、`baseline` は打牌後のシャンテン数が最小となる最初の候補を選ぶ。Type4は計算量が多いため、まず1局・1半荘で所要時間を確認する。並列度は環境変数 `RAYON_NUM_THREADS` で調整できる。

## 牌山と鳴き

- 同じ実行ファイル・設定で、対局シード、場風、親席、その親の連荘回数が同じなら同じ山になる。AIの乱数とは分離している。親が移ると連荘回数はゼロに戻る。
- 四人打ちの既定は `--wall duplicate`。配牌後の通常ツモは席順に18、17、17、18枚。ポン・チーした直後はツモらず、飛ばされた席の牌も消費しない。個人山を使い切ったら、他席の山には進まず、王牌の未使用部分から補充する。補充も含めて全体で70回まで。
- `--wall shared` は通常の麻雀と同じく、鳴きで次の牌を引く席が変わる。山の割り当て自体が異なるため比較時はモードを揃える。
- `type4` と `baseline` の共通方針は和了優先、選択した打牌で合法ならリーチ。四人打ちはロン、ポン、チーの順で判定し、鳴いて一枚切った後の最小シャンテン数が改善する場合に鳴く。カンは選択しない。点数と半荘終了はコアの標準ルールに従う。

## 席ごとに判断方針を切り替える

```sh
# 四人打ち専用の検証用AIを起家と西家に置く
cargo run --release -p simulator -- --mode 4p --seed 0 --games 2 --players mock,baseline,mock,baseline

# 一人打ちを省略して、対象1席を4通りに入れ替えて比較する
python -X utf8 -B .rulesync/skills/analyze-mahjong-ai/scripts/measure.py --target mock --reference baseline --solo 0 --hanchan 4
```

`mock` は接続確認用。立直と副露はせず、誰かの立直が成立するまでは最小シャンテン優先、その後はツモ切りする。和了は常に受ける。次局で立直の記憶を消す。`--ai mock` なら4席ともこの方針になる。`--solo 0` の比較結果では `solo` は `null` になる。

### AIを追加する場合

1. `src/player.rs` の `Player` を実装する。`turn` は和了または打牌位置と立直希望を、`react` は他家の打牌への応答を返す。手牌枚数と同じ位置だけがツモ切り。チーは順子の最小牌番号を指定する。カン・途中流局は選べない。
2. `View` で自席の手牌と公開情報を参照する。席は起家からの絶対席。`Offer.riichi` は宣言希望で、成立は `notify` の `Discard` の牌フラグで確定する。鳴きは `Call` が届いた場合のみ成立する。`RoundEnd` の持ち点は精算後、`delta` は局開始からの増減。
3. 外部から利用する場合は次のビルダーに生成関数を渡す。組み込みCLIでも名前を選べるようにする場合だけ `src/strategy.rs` の `Ai` に登録する。

### ライブラリから対戦させる

呼び出し側でAIを実体化する。`simulator` 側に外部AIへの依存を追加する必要はない。以下では動作確認用の組み込みAIを別名で登録する。自作の実装を渡す場合は `|| Box::new(MyPlayer::new())` に置き換える。外部実装の例は [src/lib.rs](src/lib.rs) を参照。

```rust
use simulator::{strategy::Ai, Simulator, Wall};

fn main() -> anyhow::Result<()> {
    let sim = Simulator::builder()
        .seed(0)
        .games(100)
        .wall(Wall::Duplicate)
        .player("試作", || Ai::Mock.create())
        .player("対照", || Ai::Baseline.create())
        .player("対照", || Ai::Baseline.create())
        .player("対照", || Ai::Baseline.create())
        .build()?;
    let result = sim.run()?;
    result.save_json("result.json")?;
    Ok(())
}
```

- 1席なら一人打ち、4席なら半荘戦。`games` は試行数で、`seed` から連続するシードを使いRayonで並列実行する。同名の席も合算しない。`run()` を呼ぶたびに全席・全試行で新しいインスタンスを作る。
- 生成関数は `Fn + Send + Sync + 'static`。共有したい読み取り専用データは実行前に読み込み、`Arc` を `move` クロージャに渡す。生成に失敗する場合は `try_player("試作", || Ok(Box::new(MyPlayer::new()?)))` を使う。失敗時はシード・席・名前付きのエラーになり、部分集計は返らない。
- `run()` の代わりに `run_rotated()` を使うと、同じシード範囲で席を循環させ、4配置分の `Report` を返す。上記なら計400半荘。結果の添字は「試作」の席番号に対応する。対照だけの卓も必要な場合は別途実行する。
- `Report::as_json()` で集計値を参照し、`to_json()` で整形済み文字列を取得できる。`save_json()` は同名ファイルを上書きする。外部登録席には却下件数が0でも診断欄を出す。組み込みCLIと同じ対応モード・診断欄にする場合は `Ai::Baseline.register(builder)` のように登録する。

ロン、ポン、チーの順に解決する。合法なロン・ツモを見送った場合、立直していなければ次の自分の手番（ポン・チー後も含む）の打牌まで、立直後なら局終了までロンできない。違法な立直は通常打牌、違法な他家への応答は見送りとし、席別の `rejected_actions`（`riichi`、`ron`、`pon`、`chi`）に記録する。競合負けや戦略的な見送りは含まない。従来のAIで却下がなければ項目を省略する。不正な打牌位置やツモ和了は代打せず、シード・局・席と応答を示して中止する。

## JSONの読み方

標準出力に集計JSONを表示する。`--output` にも同じ内容を保存する。率は0〜1、分母が0なら0。`players` は席別で、同名AIでも合算しない。

- `games` は指定した試行数、`rounds` は連荘を含む総局数、`draws` は流局数。
- `wins` は和了数。`win_rate`、`riichi_rate`、`deal_in_rate`、`call_rate` の分母は総局数。複数回鳴いても副露は1局と数え、複数ロンでも放銃は1局と数える。
- `average_win_points` は和了時平均点、`points_per_round` は和了点合計÷総局数。`average_win_turn` は本人のツモ回数（ロンは次のツモを迎える巡目）。`tenpai_on_draw_rate` は流局時聴牌局数÷流局数。`yaku` は役名ごとの回数と和了数に対する割合。
- 四人打ちの `ranks` と `rank_rates` は1位から4位の回数と割合。同点時は起家に近い順。`average_rank` は平均順位、`average_final_score` は平均最終持ち点、`net_per_round` は開始点からの持ち点増減の合計÷総局数。

## 比較時の注意

- 固定するのは各席の個人山。使い切った後の補充牌は全席共通で、王牌の位置 4, 9, 3, 8, 2, 7, 1, 6（0始まり）を補充が必要になった順に使う。表示牌0・裏表示牌5・嶺上牌10〜13は使わない。補充が8枚を超える場合は牌を重複させたり流局扱いにしたりせず、該当シード付きのエラーで中止する。
- 一人打ちは親の和了点を使用する。和了点の集計には供託支出を含めない。半荘終了時の未回収供託は各席の持ち点には含まれない。
- 鳴き判断は役の有無を予測しないため、役なしの聴牌になる場合がある。役の認定は既存コアの実装範囲に従う。異なるプラットフォーム・依存ライブラリのバージョン間ではAIの乱数列の一致は保証しない。
