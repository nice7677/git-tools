import { beforeEach, describe, expect, it, vi } from "vitest";
import type { TrustInfo } from "../../api/types";

const calls: [string, Record<string, unknown> | undefined][] = [];
let backend: (command: string, args: Record<string, unknown>) => unknown = () => null;
vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (command: string, args: Record<string, unknown>) => { calls.push([command, args]); return backend(command, args); },
}));

const { api } = await import("../../api/git");
const { useStore } = await import("../../store");
const { askAtOpening, changeTrust } = await import("./trust");
const { found } = await import("./text");

const info = (trust: TrustInfo["trust"], more: Partial<TrustInfo> = {}): TrustInfo => ({ trust, readable: true, settings: [], hooks: [], problem: null, ...more });
const ACTION = "Folder not trusted: this action can run programs";
const SETTINGS = "Folder not trusted: its Git settings contain “filter.x.clean”";
const tick = () => new Promise((r) => setTimeout(r, 0));
const named = (c: string) => calls.filter(([n]) => n === c);
let saved: TrustInfo;

beforeEach(() => {
  calls.length = 0;
  saved = info("unknown");
  useStore.setState({ repo: "/r", trust: saved, trustAsk: null, notes: [] });
  backend = (command, args) => {
    if (command === "trust_state") return saved;
    if (command === "trust_set") return (saved = info(args.trusted ? "trusted" : "restricted"));
    if (command === "commit") { if (saved.trust !== "trusted") throw ACTION; return "done"; }
    return [];
  };
});

describe("at opening", () => {
  it("asks once, and remembers either answer", async () => {
    for (const [answer, trust] of [["trust", "trusted"], ["viewOnly", "restricted"]] as const) {
      saved = info("unknown");
      const asked = askAtOpening("/r", saved);
      await tick();
      useStore.getState().trustAsk!.resolve(answer);
      await asked;
      expect(useStore.getState().trust?.trust).toBe(trust);
      expect(useStore.getState().trustAsk).toBeNull();
      await askAtOpening("/r", saved);
      expect(useStore.getState().trustAsk).toBeNull();
    }
    expect(named("trust_set").length).toBe(2);
  });

  it("saves nothing without an answer", async () => {
    const asked = askAtOpening("/r", saved);
    await tick();
    useStore.getState().trustAsk!.resolve("later");
    await asked;
    expect(named("trust_set")).toEqual([]);
    expect(useStore.getState().trust?.trust).toBe("unknown");
  });
});

describe("an action that needs trust", () => {
  it("goes on once the folder is trusted, with one question for several", async () => {
    const both = Promise.all([api.commit("/r", "a", [], false), api.commit("/r", "b", [], false)]);
    await tick();
    expect(useStore.getState().trustAsk?.forAction).toBe(true);
    useStore.getState().trustAsk!.resolve("trust");
    expect(await both).toEqual(["done", "done"]);
    expect(named("trust_set").length).toBe(1);
  });

  it("is not done otherwise", async () => {
    const one = api.commit("/r", "a", [], false).catch((e) => e);
    await tick();
    useStore.getState().trustAsk!.resolve("later");
    expect(await one).toBe(ACTION);
    expect(named("commit").length).toBe(1);
  });

  it("is not repeated for other errors", async () => {
    backend = () => { throw "nothing to commit"; };
    await expect(api.commit("/r", "a", [], false)).rejects.toBe("nothing to commit");
    expect(calls.length).toBe(1);
  });
});

describe("a folder that cannot be read", () => {
  it("is not read, and said so in the window instead of a message", async () => {
    const unreadable = info("unknown", { readable: false, settings: ["filter.x.clean"] });
    const usual = backend;
    backend = (c, a) => { if (c === "status") throw SETTINGS; return usual(c, a); };
    saved = unreadable;
    await useStore.getState().refresh();
    await tick();
    expect(useStore.getState().trust).toEqual(unreadable);
    expect(useStore.getState().notes).toEqual([]);
    calls.length = 0;
    await useStore.getState().refresh();
    await tick();
    expect(calls.map(([c]) => c)).toEqual(["trust_state"]);

    // the settings were removed in a terminal
    saved = info("unknown");
    backend = usual;
    await useStore.getState().refresh();
    await tick();
    expect(useStore.getState().trust?.readable).toBe(true);
    expect(named("status").length).toBe(1);
  });
});

it("trust can be taken back", async () => {
  saved = info("trusted");
  useStore.setState({ trust: saved });
  await changeTrust();
  expect(named("trust_set")).toEqual([["trust_set", { repo: "/r", trusted: false }]]);
  expect(useStore.getState().trust?.trust).toBe("restricted");
});

it("names what was found", () => {
  expect(found(info("unknown"))).toEqual([]);
  const text = found(info("unknown", { settings: ["a", "b", "c", "d", "e", "f", "g", "h"], hooks: ["pre-commit"] }));
  expect(text[0]).toContain("a, b, c, d, e, f and 2 more");
  expect(text[1]).toContain("pre-commit");
});
