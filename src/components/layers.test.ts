import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { frontModal, type Layer, LAYER, OVER_LAYERS, pushLayer, reachable, removeLayer, watchLayers } from "./layers";

/** As much of an element as the layers need. */
class El {
  focus = vi.fn();
  constructor(private parent?: El, private attr?: string) {}
  contains(o: El | undefined): boolean { for (; o; o = o.parent) if (o === this) return true; return false; }
  closest(sel: string): El | null { return sel === `[${this.attr}]` ? this : (this.parent?.closest(sel) ?? null); }
}
const dom = (e: El) => e as unknown as HTMLElement;

let handlers: Record<string, (e: unknown) => void>;
let stop: () => void;
let opened: Layer[];
const open = (modal = true, escape = true) => {
  const el = new El(undefined, LAYER);
  const onEscape = vi.fn();
  const layer: Layer = { el: dom(el), modal, onEscape: escape ? onEscape : undefined };
  opened.push(layer);
  return { el, layer, onEscape, z: pushLayer(layer) };
};
const press = (key: string, repeat = false) => {
  const e = { key, repeat, preventDefault: vi.fn(), stopImmediatePropagation: vi.fn() };
  handlers.keydown(e);
  return e.stopImmediatePropagation.mock.calls.length > 0;
};

beforeEach(() => {
  handlers = {}; opened = [];
  stop = watchLayers({ addEventListener: (t: string, h: never) => { handlers[t] = h; }, removeEventListener: (t: string) => { delete handlers[t]; } } as never);
});
afterEach(() => { opened.forEach(removeLayer); stop(); expect(handlers).toEqual({}); });

describe("layers", () => {
  it("shows what was opened last in front, and below the notifications", () => {
    const merge = open(true, false), confirm = open(), trust = open();
    expect(merge.z).toBeLessThan(confirm.z);
    expect(confirm.z).toBeLessThan(trust.z);
    expect(trust.z).toBeLessThan(980);
    removeLayer(confirm.layer);
    expect(open().z).toBeGreaterThan(trust.z);
  });

  it("gives Escape to the window in front only", () => {
    const below = open(), front = open();
    expect(press("Escape")).toBe(true);
    expect(front.onEscape).toHaveBeenCalledTimes(1);
    expect(below.onEscape).not.toHaveBeenCalled();
    removeLayer(front.layer);
    press("Escape");
    expect(below.onEscape).toHaveBeenCalledTimes(1);
  });

  it("leaves Escape to the focused element when the window in front does not use it", () => {
    const below = open();
    open(true, false);
    expect(press("Escape")).toBe(false);
    expect(below.onEscape).not.toHaveBeenCalled();
  });

  it("closes a menu before the window under it", () => {
    const dialog = open(), menu = open(false);
    press("Escape");
    expect(menu.onEscape).toHaveBeenCalledTimes(1);
    expect(dialog.onEscape).not.toHaveBeenCalled();
    expect(frontModal()).toBe(dialog.layer);
  });

  it("does not take a key that is still held down for an answer to a new window", () => {
    open(true, false);
    expect(press("Enter")).toBe(false);
    const confirm = open();
    expect(press("Enter", true)).toBe(true);
    expect(press("Enter")).toBe(false);
    removeLayer(confirm.layer);
    expect(press("Enter", true)).toBe(true);
    expect(press("Enter")).toBe(false);
    expect(press("Enter", true)).toBe(false);
  });

  it("keeps the focus out of what is behind a window", () => {
    const main = new El();
    expect(reachable(dom(main))).toBe(true);
    const merge = open(true, false), confirm = open(), menu = open(false);
    const focus = (el: El) => handlers.focusin({ target: el });
    for (const behind of [main, new El(merge.el)]) {
      confirm.el.focus.mockClear();
      focus(behind);
      expect(confirm.el.focus).toHaveBeenCalledTimes(1);
    }
    confirm.el.focus.mockClear();
    for (const ok of [new El(confirm.el), new El(menu.el), new El(new El(undefined, OVER_LAYERS)), new El(new El(undefined, LAYER))]) focus(ok);
    expect(confirm.el.focus).not.toHaveBeenCalled();
  });
});
