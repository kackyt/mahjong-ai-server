import type { Pai } from "../../../features/mahjong/types";
import { Tile } from "../Tile";

export function River({ tiles }: { tiles: Pai[] }) {
  return (
    <section className="table-river" aria-label="捨て牌">
      {tiles
        .filter((p) => !p.isNakare)
        .map((p) => (
          <div
            key={`${p.paiNum}-${p.id}`}
            className={p.isRiichi ? "sideways" : undefined}
            style={{ opacity: p.isTsumogiri ? 0.65 : 1 }}
            title={p.isRiichi ? "立直宣言牌" : p.isTsumogiri ? "ツモ切り" : "手出し"}
          >
            <Tile pai={p} className="table-tile" />
          </div>
        ))}
    </section>
  );
}
