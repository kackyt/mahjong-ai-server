export type PaiNum = number; // 0-33

// 0-8: Manzu (1-9)
// 9-17: Pinzu (1-9)
// 18-26: Souzu (1-9)
// 27-33: Zihai (Ton, Nan, Sha, Pei, Haku, Hatsu, Chun)

export interface Pai {
  paiNum: PaiNum;
  id: number; // 0-3 (same tile identifier)
  isTsumogiri: boolean;
  isRiichi: boolean;
  isNakare: boolean;
}

export type GameMode = "solo" | "vsai";

export interface GameRules {
  kuitan: boolean;
  atozuke: boolean;
  pinfuTsumo: boolean;
  players: 1 | 4;
}

export const defaultRules: GameRules = {
  kuitan: true,
  atozuke: true,
  pinfuTsumo: true,
  players: 4,
};

export type Action =
  | { type: "discard" | "riichi"; index: number }
  | { type: "ai" | "tsumo" | "ron" | "pon" | "pass" | "next" };

export interface Snapshot {
  phase: "player" | "ai" | "reaction" | "handEnd" | "matchEnd";
  round: [number, number, number];
  turn: number;
  remaining: number;
  sticks: number;
  scores: number[];
  ranks: number[];
  handCounts: number[];
  tehai: Pai[];
  tsumohai: Pai | null;
  rivers: Pai[][];
  melds: Pai[][];
  dora: Pai[];
  ura: Pai[];
  shanten: number;
  riichi: boolean;
  canRiichi: boolean;
  canTsumo: boolean;
  reaction: { from: number; tile: Pai; ron: boolean; pon: boolean } | null;
  result: string | null;
  rules: GameRules;
}

export interface Engine {
  init(rules: GameRules): Promise<Snapshot>;
  dispatch(action: Action): Promise<Snapshot>;
}
