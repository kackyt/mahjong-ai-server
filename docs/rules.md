# Rust版の対局ルール

通常の対局では `GameStateT::create` が `RuleT::standard()` を使う。個別に指定する場合は次のように開始する。FlatBuffers が生成する `RuleT::default()` は全項目がゼロまたは false になる。

```rust
use mahjong_core::{mahjong_generated::open_mahjong::{GameStateT, RuleT}, play_log::PlayLog};

let mut game = GameStateT::default();
let mut log = PlayLog::new();
let mut rule = RuleT::standard();
rule.enable_kuitan = false;
rule.enable_kiriage = true;
rule.aka_type = 1;
game.create_with_rule(b"test", 4, &mut log, rule);
game.shuffle();
game.start(&mut log);
```

## 採用した条件

| 設定 | 標準値 | 動作 |
|---|---|---|
| initial_score | 25000 | 各家の開始点 |
| enable_kuitan | true | 副露時も断么九を認める |
| enable_atozuke / enable_kansaki | true / false | 前者が無効または後者が有効なら、役牌だけで和了するには最初の鳴きが役牌であることが必要。暗槓は鳴き順から除く。全待ちで役の確定を求める完全先付けの判定は含まない |
| disable_pinfu_tsumo | false | true なら平和ツモを認めずツモ符を加算 |
| enable_kiriage | false | 4翻30符と3翻60符を満貫にする |
| enable_ryanhan_shibari | false | 5本場以降はドラを除いて2翻以上必要。役満は対象外 |
| aka_type | 0 | 0 はなし、1 は各色の五の ID 0、2 はさらに五筒の ID 1 も赤ドラ |
| uradora_type | 2 | 0 はなし、1 は最初の1枚、2 は槓裏を含む。立直時のみ加算 |
| enable_kuinaoshi | true | false で鳴き直後の現物と筋食い替えを禁止 |
| enable_minus_riichi | true | 1000点未満でも立直を許可。成立時は1000点を供託 |
| furiten_riichi_type | 0 | 0 はフリテン立直禁止、1 は許可。宣言牌も判定対象。自分の河に待ち牌があればロン不可 |
| kan_in_riichi | 1 | 0 は禁止、1 はツモ牌で待ちを変えない暗槓を許可 |
| enable_pao | false | 大三元と大四喜の最後の対象面子を鳴かせた家が責任払い。ツモは全額、ロンは放銃者と折半。複合役満は該当分のみ |
| enable_wareme | false | 四人対局で割れ目の家が関わる和了点の授受を倍にする。本場と供託は除外。開門のサイコロ情報がないため、対局ID、場風、親、本場から対象席を決める。対象は wareme() で取得可能 |
| double_ron_type | 0 | ron_claims で 0 は頭ハネ、1 は複数ロン。供託は放銃者の下家から最も近い和了者へ。本場は各和了者に加算 |
| enable_keiten | true | 流局時に形式聴牌を認める。false では少なくとも一つの待ちでロン役が必要。自分の河によるフリテンは不問 |
| oyanagare_type | 15 | 東南西北の順に下位ビットを割り当て、1 の場では流局時に親がノーテンなら親流れ |
| enable_tobi | true | 局の精算後に持ち点が負の家があれば終局 |
| enable_agariyame | false | 最終局で親が和了して首位なら終了。同点は起家に近い順 |
| nannyu_score / shanyu_score | -1 / 0 | 南入と西入の条件。負数は必ず進む、0 は延長なし、正数は首位が指定点未満なら延長し、到達した局で終了 |
| enable_glass_pai | false | AIブリッジの MJMI_GETVISIBLEHAIS に他家手牌の ID 0～2 を含める。ID 3 は非公開 |

## 局の進行

流局時は `nagare(&mut log)` で四人対局のノーテン罰符合計3000点を精算し、返された聴牌者一覧を `next_kyoku(&ready, true)` に渡す。和了時は精算後に `next_kyoku(&winners, false)` を呼ぶ。返り値が true なら終局。false のときだけ次局を開始する。

複数人のロン宣言は同じ捨て牌についてまとめて `ron_claims` に渡す。単独宣言の `ron_agari` を繰り返すと頭ハネ判定は行われない。

ブラウザ版は別の TypeScript 実装で、設定画面の対象は喰いタン、後付け、平和ツモの3項目。
