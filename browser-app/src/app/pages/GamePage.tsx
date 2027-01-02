import { useEffect, useRef, useState } from "react";
import { useNavigate, useSearchParams } from "react-router-dom";
import { GameLayout } from "../../components/layouts/GameLayout";
import { Button } from "../../components/ui/Button";
import { Hand } from "../../components/ui/Hand";
import { MahjongTable } from "../../components/ui/MahjongTable";
import { Tile } from "../../components/ui/Tile";
import { useGameStore } from "../../features/game/store/gameStore";
import { defaultRules, type GameRules } from "../../features/mahjong/types";

const row = {
  display: "flex",
  alignItems: "center",
  justifyContent: "center",
  gap: 10,
  flexWrap: "wrap",
} as const;
const seat = (n: number) => (n === 0 ? "自分" : `AI ${n}`);

export const GamePage = () => {
  const navigate = useNavigate();
  const [searchParams] = useSearchParams();
  const mode = searchParams.get("mode") === "solo" ? "solo" : "vsai";
  const players: 1 | 4 = mode === "solo" ? 1 : 4;
  const { game, busy, error, init, dispose, dispatch, auto, setAuto } = useGameStore();
  const [declaring, setDeclaring] = useState(false);
  const [rules, setRules] = useState<GameRules>({ ...defaultRules, players });
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    void init({ ...defaultRules, players });
    return dispose;
  }, [init, dispose, players]);
  useEffect(() => {
    if (!game || busy || error || game.result) return;
    if (game.phase !== "ai" && !auto) return;
    const timer = setTimeout(() => void dispatch({ type: "ai" }), game.phase === "ai" ? 180 : 420);
    return () => clearTimeout(timer);
  }, [game, auto, busy, error, dispatch]);

  function restart(next?: GameRules) {
    setDeclaring(false);
    void init(next ? { ...next, players } : { ...defaultRules, players });
  }
  if (!game)
    return (
      <main style={{ ...row, minHeight: "100vh" }}>
        {error ? (
          <>
            <span role="alert">{error}</span>
            <Button onClick={() => restart()}>再試行</Button>
          </>
        ) : (
          "対局を準備中…"
        )}
      </main>
    );
  const manual = game.phase === "player" && !busy && !auto;
  const discard = (index: number) => {
    if (!manual) return;
    void dispatch({ type: declaring ? "riichi" : "discard", index });
    setDeclaring(false);
  };
  const header = (
    <>
      <div style={{ ...row, justifyContent: "space-between" }}>
        <strong>OpenMahjong</strong>
        <div style={row}>
          <Button onClick={() => navigate("/")}>タイトル</Button>
          <Button
            onClick={() => {
              if (confirm("点数をリセットして新規対局を始めますか？")) restart();
            }}
          >
            リセット
          </Button>
          <Button
            onClick={() => {
              setRules(game.rules);
              setAuto(false);
              dialog.current?.showModal();
            }}
          >
            ルール
          </Button>
          <Button
            onClick={() => {
              setDeclaring(false);
              setAuto(!auto);
            }}
          >
            自動打牌 {auto ? "ON" : "OFF"}
          </Button>
        </div>
      </div>
      <dialog ref={dialog} style={{ margin: "auto", padding: 24, borderRadius: 12 }}>
        <form method="dialog">
          <h3>対局ルール</h3>
          {(
            [
              ["kuitan", "喰いタン"],
              ["atozuke", "後付け"],
              ["pinfuTsumo", "平和ツモ"],
            ] as const
          ).map(([key, label]) => (
            <label key={key} style={{ display: "block", marginBlock: 12 }}>
              <input
                type="checkbox"
                checked={rules[key]}
                onChange={(e) => setRules({ ...rules, [key]: e.target.checked })}
              />{" "}
              {label}あり
            </label>
          ))}
          <button type="submit">キャンセル</button>　
          <button type="submit" onClick={() => restart(rules)}>
            適用して新規対局
          </button>
        </form>
      </dialog>
    </>
  );
  const main = <MahjongTable game={game} />;
  const response = game.reaction;
  const footer = (
    <>
      {error && (
        <div role="alert" style={row}>
          {error}
          <Button onClick={() => restart()}>再初期化</Button>
        </div>
      )}
      <div style={row}>
        {response ? (
          <>
            {seat(response.from)} の捨て牌 <Tile pai={response.tile} />
            {response.ron && (
              <Button disabled={busy || auto} onClick={() => dispatch({ type: "ron" })}>
                ロン
              </Button>
            )}
            {response.pon && (
              <Button disabled={busy || auto} onClick={() => dispatch({ type: "pon" })}>
                ポン
              </Button>
            )}
            <Button disabled={busy || auto} onClick={() => dispatch({ type: "pass" })}>
              見送り
            </Button>
          </>
        ) : (
          <>
            <span>
              {seat(game.turn)}の手番{"　"}
              {game.riichi
                ? "立直中"
                : game.shanten === -1
                  ? "和了形"
                  : game.shanten === 0
                    ? "聴牌"
                    : `${game.shanten}シャンテン`}
            </span>
            <Button disabled={!manual || !game.canRiichi} onClick={() => setDeclaring(!declaring)}>
              {declaring ? "立直を取り消す" : "立直"}
            </Button>
            <Button
              disabled={!manual || !game.canTsumo}
              onClick={() => {
                setDeclaring(false);
                void dispatch({ type: "tsumo" });
              }}
            >
              ツモ和了
            </Button>
          </>
        )}
      </div>
      <div style={{ overflowX: "auto" }}>
        <div style={{ ...row, flexWrap: "nowrap", width: "max-content", margin: "auto" }}>
          <Hand
            tehai={game.tehai}
            tsumo={game.tsumohai}
            disableInteraction={!manual}
            onClickTile={game.riichi ? undefined : discard}
            onClickTsumo={() => discard(game.tehai.length)}
          />
          {game.melds[0].map((p) => (
            <Tile key={`${p.paiNum}-${p.id}`} pai={p} />
          ))}
        </div>
      </div>
    </>
  );
  const overlay = game.result && (
    <div style={{ ...row, flexDirection: "column", height: "100%", background: "#000d" }}>
      <h2>
        {game.phase === "matchEnd" ? "終局" : "局終了"}　{game.result}
      </h2>
      {game.ura.length > 0 && (
        <div style={row}>
          裏ドラ表示牌
          {game.ura.map((p) => (
            <Tile key={p.paiNum} pai={p} />
          ))}
        </div>
      )}
      {game.ranks.map((i, rank) => (
        <div key={seat(i)}>
          {rank + 1}位　{seat(i)}　{game.scores[i]}点
        </div>
      ))}
      {error && <span role="alert">{error}</span>}
      {game.phase === "handEnd" && (
        <Button disabled={busy} onClick={() => dispatch({ type: "next" })}>
          次局へ
        </Button>
      )}
      <Button onClick={() => restart()}>新規対局</Button>
    </div>
  );
  return <GameLayout header={header} main={main} footer={footer} overlay={overlay} />;
};
