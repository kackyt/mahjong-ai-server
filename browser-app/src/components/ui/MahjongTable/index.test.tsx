import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import type { Pai } from "../../../features/mahjong/types";
import { MahjongTable } from "./index";

const tile = (paiNum: number): Pai => ({
  paiNum,
  id: 1,
  isRiichi: false,
  isTsumogiri: false,
  isNakare: false,
});

it("四家の河を表示し、鳴かれた牌は副露にだけ表示する", () => {
  const html = renderToStaticMarkup(
    <MahjongTable
      game={{
        round: [1, 2, 3],
        remaining: 28,
        sticks: 1,
        turn: 1,
        scores: [22000, 26000, 25000, 26000],
        dora: [tile(27)],
        rivers: [
          [tile(0)],
          [tile(1), { ...tile(4), isNakare: true }],
          [{ ...tile(2), isRiichi: true }],
          [{ ...tile(3), isTsumogiri: true }],
        ],
        melds: [[], [], [tile(4)], []],
        reaction: null,
        result: null,
      }}
    />,
  );
  for (const n of [1, 2, 3, 4, 5])
    expect(html.match(new RegExp(`<img [^>]*man${n}.gif`, "g"))).toHaveLength(1);
  expect(html).toContain("南3局");
  expect(html).toContain('aria-current="true"');
  expect(html).toContain("立直宣言牌");
  expect(html).toContain("ツモ切り");
});
