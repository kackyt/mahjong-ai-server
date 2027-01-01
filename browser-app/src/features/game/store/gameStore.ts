import { wrap } from "comlink";
import { create } from "zustand";
import {
  type Action,
  defaultRules,
  type Engine,
  type GameRules,
  type Snapshot,
} from "../../mahjong/types";

type Client = Engine & { close(): void };
function connect(): Client {
  const worker = new Worker(new URL("../engine.worker.ts", import.meta.url), { type: "module" });
  const engine = wrap<Engine>(worker);
  // Worker 自体の読み込み失敗や終了時にも、応答待ちの呼び出しを解放する。
  let cancel!: (error: Error) => void;
  const stopped = new Promise<never>((_, reject) => {
    cancel = reject;
  });
  worker.onerror = (event) => cancel(new Error(event.message || "Worker の読み込みに失敗しました"));
  worker.onmessageerror = () => cancel(new Error("Worker の応答を読み取れません"));
  return {
    init: (rules) => Promise.race([engine.init(rules), stopped]),
    dispatch: (action) => Promise.race([engine.dispatch(action), stopped]),
    close() {
      cancel(new Error("対局終了"));
      worker.terminate();
    },
  };
}

interface Store {
  auto: boolean;
  setAuto(enabled: boolean): void;
  game: Snapshot | null;
  busy: boolean;
  error: string | null;
  init(rules?: GameRules): Promise<void>;
  dispatch(action: Action): Promise<void>;
  dispose(): void;
}

export function createGameStore(factory: () => Client = connect) {
  let current: Client | undefined;
  let appliedRules = defaultRules;
  return create<Store>((set, get) => {
    async function request(client: Client, run: () => Promise<Snapshot>) {
      set({ busy: true, error: null });
      try {
        const game = await run();
        if (current === client) set({ game, busy: false });
      } catch (error) {
        if (current === client) set({ busy: false, error: String(error) });
      }
    }
    return {
      auto: false,
      setAuto(auto) {
        set(auto ? { auto, error: null } : { auto });
      },
      game: null,
      busy: false,
      error: null,
      dispose() {
        current?.close();
        current = undefined;
        set({ game: null, busy: false, error: null, auto: false });
      },
      async init(rules = appliedRules) {
        appliedRules = rules;
        get().dispose();
        try {
          const client = factory();
          current = client;
          await request(client, () => client.init(rules));
        } catch (error) {
          set({ error: String(error) });
        }
      },
      async dispatch(action) {
        const client = current;
        if (!client || get().busy || !get().game) return;
        await request(client, () => client.dispatch(action));
      },
    };
  });
}
export const useGameStore = createGameStore();
