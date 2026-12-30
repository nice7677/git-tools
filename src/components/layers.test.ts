import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { frontModal, type Layer, LAYER, OVER_LAYERS, pushLayer, reachable, removeLayer, watchLayers } from "./layers";

/** As much of an element as the layers need. */
class El {
  focus = vi.fn();
  style = { zIndex: "" };
  constructor(private parent?: El, private attr?: string) {}
  contains(o: El | undefined): boolean { for (; o; o = o.parent) if (o === this) return true; return false; }
  closest(sel: string): El | null { return sel === `[${this.attr}]` ? this : (this.parent?.closest(sel) ?? null); }
}
const dom = (e: El) => e as unknown as HTMLElement;

let handlers: Record<string, (e: unknown) => void>;
let stop: () => void;
let opened: Layer[];
const open = (modal = true, escape = true, kind?: Layer["kind"]) => {
  const el = new El(undefined, LAYER);
  const onEscape = vi.fn();
  const layer: Layer = { el: dom(el), modal, kind, onEscape: escape ? onEscape : undefined };
  opened.push(layer);
  pushLayer(layer);
  return { el, layer, onEscape, z: Number(el.style.zIndex) };
};
/** Sends an event; returns whether it was kept from everything else. */
const send = (type: string, props: object) => {
  const e = { type, preventDefault: vi.fn(), stopImmediatePropagation: vi.fn(), ...props };
  handlers[type](e);
  return e.stopImmediatePropagation.mock.calls.length > 0;
};
const press = (key: string, repeat = false) => send("keydown", { key, repeat });
const click = (timeStamp: number, detail: number, clientX = 100) =>
  [send("mousedown", { button: 0, timeStamp, detail, clientX, clientY: 100 }), send("click", { detail })];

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

  it("keeps a held key from a new window also when another key is pressed meanwhile", () => {
    press("Enter");
    open();
    press("Shift");
    expect(press("Enter", true)).toBe(true);
    expect(press("Enter")).toBe(false);
  });

  it("does not press a button with the rest of a key that has closed a window", () => {
    const stash = open();
    expect(press("Enter")).toBe(false);
    removeLayer(stash.layer);
    expect(send("keypress", { key: "Enter" })).toBe(true);
    expect(send("keyup", { key: "Enter" })).toBe(true);
    press("Enter");
    expect(send("keypress", { key: "Enter" })).toBe(false);
    expect(send("keyup", { key: "Enter" })).toBe(false);
  });

  it("leaves Escape and Enter to the input method while it composes", () => {
    const { onEscape } = open();
    for (const how of [{ isComposing: true }, { keyCode: 229 }]) {
      const preventDefault = vi.fn();
      for (const key of ["Escape", "Enter"]) expect(send("keydown", { key, preventDefault, ...how })).toBe(true);
      expect(preventDefault).not.toHaveBeenCalled();
      expect(send("keydown", { key: "ㅎ", ...how })).toBe(false);
    }
    expect(onEscape).not.toHaveBeenCalled();
    press("Escape");
    expect(onEscape).toHaveBeenCalledTimes(1);
  });

  it("does not use the second press of a double click in a window that the first one opened", () => {
    expect(click(1000, 1)).toEqual([false, false]);
    const confirm = open();
    expect(click(1200, 2)).toEqual([true, true]);
    expect(click(1400, 3)).toEqual([true, true]);
    expect(click(3000, 1)).toEqual([false, false]);
    expect(click(3200, 2)).toEqual([false, false]);
    removeLayer(confirm.layer);
    // quickly, but somewhere else
    expect(click(3400, 1, 300)).toEqual([false, false]);
    open();
    // the same place, counted as a click of its own
    expect(click(3600, 1, 301)).toEqual([true, true]);
  });

  it("keeps a question in front of a window that opens by itself", () => {
    const merge = open(true, false), question = open(true, true, "question"), list = open();
    expect(list.z).toBeGreaterThan(merge.z);
    expect(list.z).toBeLessThan(question.z);
    expect(frontModal()).toBe(question.layer);
    press("Escape");
    expect(question.onEscape).toHaveBeenCalledTimes(1);
    expect(list.onEscape).not.toHaveBeenCalled();
  });

  it("shows a menu in front of the notifications, until a window opens", () => {
    const dialog = open(), menu = open(false, true, "menu");
    expect(menu.z).toBeGreaterThan(980);
    expect(frontModal()).toBe(dialog.layer);
    open(true, true, "question");
    expect(menu.onEscape).toHaveBeenCalledTimes(1);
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
