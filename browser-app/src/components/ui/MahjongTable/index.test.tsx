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
        handCounts: [13, 14, 10, 13],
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
  expect(html.match(/<img [^>]*ura\.gif/g)).toHaveLength(37);
});

it("1人打ちモードでは自席のみ表示し、対戦相手の裏向き手牌を表示しない", () => {
  const html = renderToStaticMarkup(
    <MahjongTable
      game={{
        round: [0, 0, 0],
        remaining: 69,
        sticks: 0,
        turn: 0,
        scores: [25000],
        handCounts: [14],
        dora: [tile(27)],
        rivers: [[tile(0)]],
        melds: [[]],
        reaction: null,
        result: null,
      }}
    />,
  );
  expect(html).toContain("自分");
  expect(html).not.toContain("AI 1");
  expect(html).not.toContain("ura.gif");
});
