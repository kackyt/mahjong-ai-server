import { expose } from "comlink";
import initWasm, { Game } from "../../../../mahjong_wasm/pkg/mahjong_wasm.js";
import wasmUrl from "../../../../mahjong_wasm/pkg/mahjong_wasm_bg.wasm?url";
import type { Engine } from "../mahjong/types";

let game: Game | undefined;
const engine: Engine = {
  async init(rules) {
    await initWasm({ module_or_path: wasmUrl });
    game?.free();
    game = new Game(JSON.stringify(rules));
    return JSON.parse(game.view());
  },
  async dispatch(action) {
    if (!game) throw new Error("対局が開始されていません");
    return JSON.parse(game.apply(JSON.stringify(action)));
  },
};
expose(engine);
