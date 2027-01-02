import { css } from "../../../../styled-system/css";
import type { Snapshot } from "../../../features/mahjong/types";
import { River } from "../River";
import { Tile } from "../Tile";
import "./table.css";

type TableState = Pick<
  Snapshot,
  | "round"
  | "turn"
  | "scores"
  | "handCounts"
  | "remaining"
  | "sticks"
  | "dora"
  | "rivers"
  | "melds"
  | "reaction"
  | "result"
>;
const seats = ["自分", "下家 AI 1", "対面 AI 2", "上家 AI 3"];
const handSlots = Array.from({ length: 14 }, (_, i) => i);

// 対戦相手の手牌と副露を並べるラックのスタイル（Panda CSS）
const opponentRackStyle = css({
  position: "absolute",
  left: "34%",
  right: "2%",
  bottom: "1%",
  display: "flex",
  alignItems: "flex-end",
  justifyContent: "space-between",
  gap: "1cqmin",
});

// 対戦相手の裏向き手牌のスタイル（14枚並んでも重ならないサイズに調整）
const opponentHandStyle = css({
  display: "flex",
  alignItems: "flex-end",
  gap: "0.25cqmin",
  "& > div": { width: "2.8cqmin", display: "block" },
  "& img": { height: "3.9cqmin" },
});

// 対戦相手の副露表示スタイル（ラック内で右側に並べる）
const openMeldsStyle = css({
  display: "flex",
  alignItems: "center",
  gap: "0.4cqmin",
  "& > :nth-child(3n+1)": { marginLeft: "0.6cqmin" },
  "& > div": { width: "3.2cqmin", display: "block" },
  "& img": { height: "4.4cqmin" },
});

export function MahjongTable({ game }: { game: TableState }) {
  const [wind, dealer, honba] = game.round;
  const active = game.reaction ? 0 : game.turn;
  const activeSeats = game.scores.length === 1 ? ["自分"] : seats;
  return (
    <div className="table-area">
      <div className="mahjong-table">
        <div className="round-info">
          <strong>
            {"東南西北"[wind]}
            {dealer + 1}局
          </strong>
          <span>
            {honba}本場　供託 {game.sticks}本
          </span>
          <span>
            残り <b>{game.remaining}</b> 枚
          </span>
          <div className="indicators">
            ドラ表示牌{" "}
            {game.dora.map((p) => (
              <Tile className="table-tile" key={`${p.paiNum}-${p.id}`} pai={p} />
            ))}
          </div>
        </div>
        {activeSeats.map((name, i) => {
          const angle = -90 * i;
          return (
            <section
              className="table-seat"
              aria-label={name}
              aria-current={!game.result && active === i}
              key={name}
              style={{ transform: `rotate(${angle}deg)` }}
            >
              <div
                className="seat-label"
                style={{ transform: `translate(-50%, -50%) rotate(${-angle}deg)` }}
              >
                <strong>{"東南西北"[(i - dealer + 4) % 4]}</strong>
                <div>
                  {name}
                  <br />
                  <b>{game.scores[i].toLocaleString("ja-JP")}</b> 点
                </div>
              </div>
              <River tiles={game.rivers[i] ?? []} />
              {i !== 0 && (
                <div className={opponentRackStyle}>
                  <section className={opponentHandStyle} aria-label="相手の手牌">
                    {handSlots.slice(0, game.handCounts[i] ?? 0).map((slot) => (
                      <Tile
                        key={`${name}-hand-${slot}`}
                        isOpponent
                        pai={{
                          paiNum: 0,
                          id: slot,
                          isRiichi: false,
                          isTsumogiri: false,
                          isNakare: false,
                        }}
                      />
                    ))}
                  </section>
                  {(game.melds[i]?.length ?? 0) > 0 && (
                    <section className={openMeldsStyle} aria-label="副露">
                      {(game.melds[i] ?? []).map((p) => (
                        <Tile key={`${p.paiNum}-${p.id}`} pai={p} />
                      ))}
                    </section>
                  )}
                </div>
              )}
            </section>
          );
        })}
      </div>
    </div>
  );
}
