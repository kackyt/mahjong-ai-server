import { expect, it, vi } from "vitest";
import type { Snapshot } from "../../mahjong/types";
import { createGameStore } from "./gameStore";

const first = { remaining: 69 } as Snapshot;
const later = { remaining: 68 } as Snapshot;
function engine() {
  return { init: vi.fn(async () => first), dispatch: vi.fn(async () => later), close: vi.fn() };
}

it("二重打牌を送らず、再初期化後は古い応答を捨てる", async () => {
  const old = engine();
  let reply!: (state: Snapshot) => void;
  old.dispatch.mockImplementation(
    () =>
      new Promise((resolve) => {
        reply = resolve;
      }),
  );
  const store = createGameStore(vi.fn(engine).mockReturnValueOnce(old));
  const { init, dispatch } = store.getState();
  await init();
  const pending = dispatch({ type: "discard", index: 1 });
  await dispatch({ type: "discard", index: 2 });
  expect(old.dispatch).toHaveBeenCalledTimes(1);
  await init();
  expect(old.close).toHaveBeenCalledOnce();
  reply(later);
  await pending;
  expect(store.getState().game).toBe(first);
});

it("初期化エラーを表示し再試行できる", async () => {
  const broken = engine();
  broken.init.mockRejectedValueOnce(new Error("WASM 読込失敗"));
  const store = createGameStore(vi.fn(engine).mockReturnValueOnce(broken));
  await store.getState().init();
  expect(store.getState().error).toContain("WASM 読込失敗");
  await store.getState().init();
  expect(store.getState()).toMatchObject({ game: first, error: null, busy: false });
});

it("自動打牌を有効にすると拒否された打牌のエラーを解除する", async () => {
  const client = engine();
  client.dispatch.mockRejectedValueOnce(new Error("テンパイではありません"));
  const store = createGameStore(() => client);
  await store.getState().init();
  await store.getState().dispatch({ type: "riichi", index: 0 });
  expect(store.getState().error).toContain("テンパイ");
  store.getState().setAuto(true);
  expect(store.getState()).toMatchObject({ auto: true, error: null, game: first });
});

it("再試行は直前に適用したルールを使う", async () => {
  const rules = { kuitan: false, atozuke: true, pinfuTsumo: false, players: 4 as const };
  const broken = engine();
  broken.init.mockRejectedValueOnce(new Error("失敗"));
  const retry = engine();
  const store = createGameStore(vi.fn(() => retry).mockReturnValueOnce(broken));
  await store.getState().init(rules);
  await store.getState().init();
  expect(retry.init).toHaveBeenCalledWith(rules);
});
