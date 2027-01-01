import { expect, it } from "vitest";
import { GameProcess } from "../../game/utils/game_process";
import { MentsuType, type Pai } from "../types";
import { checkYaku } from "./agari";

const tile = (paiNum: number): Pai => ({
  paiNum, id: 0, isTsumogiri: false, isRiichi: false, isNakare: false,
});

function hand(nums: number[], ...calls: number[]) {
  const process = new GameProcess();
  process.startGame();
  const state = process.state;
  state.dora = [];
  const player = state.players[0];
  player.isTsumo = false;
  player.tehai = nums.map(tile);
  player.fuuro = calls.map(n => ({ type: MentsuType.Koutsu, paiList: [n,n,n].map(tile) }));
  return { state, player, win: (n: number) => checkYaku(player, state, tile(n)) };
}

it("平和ツモなしでは30符、ロンは平和のまま", () => {
  const { player, state, win } = hand([0,1,2, 11,12,13, 19,20,21, 6,6, 14,15]);
  player.isTsumo = true;
  expect(win(16).fu).toBe(20);
  state.rules.pinfuTsumo = false;
  expect(win(16)).toMatchObject({ fu: 30, yaku: ["門前清自摸和"] });
  player.isTsumo = false;
  expect(win(16).yaku).toContain("平和");
});

it("喰いタンなしではドラだけで和了できない", () => {
  const { state, win } = hand([11,12,13, 19,20,21, 6,6, 14,15], 2);
  state.dora = [tile(1)];
  expect(win(16).yaku).toContain("断么九");
  state.rules.kuitan = false;
  expect(win(16).han).toBe(0);
});

it("後付けなしでは役牌を鳴いた順序を確認する", () => {
  const { player, state, win } = hand([0,1,2, 6,6, 14,15], 2, 31);
  expect(win(16).han).toBe(1);
  state.rules.atozuke = false;
  expect(win(16).han).toBe(0);
  player.fuuro.reverse();
  expect(win(16).han).toBe(1);
});

it("後付けなしで最初の副露が空なら和了にしない", () => {
  const { player, state, win } = hand([0,1,2, 6,6, 14,15], 2, 31);
  state.rules.atozuke = false;
  player.fuuro[0].paiList = [];
  expect(win(16)).toMatchObject({ score: 0, han: 0 });
});
