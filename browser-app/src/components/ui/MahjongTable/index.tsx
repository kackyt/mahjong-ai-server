import type { Snapshot } from "../../../features/mahjong/types";
import { River } from "../River";
import { Tile } from "../Tile";
import "./table.css";

type TableState = Pick<
  Snapshot,
  | "round"
  | "turn"
  | "scores"
  | "remaining"
  | "sticks"
  | "dora"
  | "rivers"
  | "melds"
  | "reaction"
  | "result"
>;
const seats = ["自分", "下家 AI 1", "対面 AI 2", "上家 AI 3"];

export function MahjongTable({ game }: { game: TableState }) {
  const [wind, dealer, honba] = game.round;
  const active = game.reaction ? 0 : game.turn;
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
        {seats.map((name, i) => {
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
              <River tiles={game.rivers[i]} />
              {i !== 0 && game.melds[i].length > 0 && (
                <section className="open-melds" aria-label="副露">
                  {game.melds[i].map((p) => (
                    <Tile key={`${p.paiNum}-${p.id}`} pai={p} className="table-tile" />
                  ))}
                </section>
              )}
            </section>
          );
        })}
      </div>
    </div>
  );
}
