/**
 * The windows and menus that are open over the main window. The one opened last is in front,
 * and only it gets the keys. A question stays in front of windows that open by themselves meanwhile.
 */
export interface Layer {
  /** its outermost element */
  el: HTMLElement;
  /** covers everything behind it: neither focus nor shortcuts may get there */
  modal: boolean;
  /** `question`: nothing but another question gets in front of it; `menu`: in front of the notifications, closed by a new window */
  kind?: "question" | "menu";
  /** without it Escape is left to what has the focus */
  onEscape?: () => void;
}

/** Below the notifications (980), which are always visible. */
const WINDOWS = 900;
const QUESTIONS = 940;
const MENUS = 990;
/** Marks the outermost element of every layer. */
export const LAYER = "data-layer";
/** Marks what stays usable over every layer. */
export const OVER_LAYERS = "data-over-layers";

/** from back to front */
const open: Layer[] = [];
const front = (): Layer | undefined => open[open.length - 1];

function place(layer: Layer) {
  const base = layer.kind === "menu" ? MENUS : layer.kind === "question" ? QUESTIONS : WINDOWS;
  const below = open.filter((o) => o !== layer && o.kind === layer.kind).map((o) => Number(o.el.style.zIndex));
  layer.el.style.zIndex = String(Math.max(base, ...below) + 1);
}

/** Puts a layer in front, but a window that is not a question behind the questions. */
export function pushLayer(layer: Layer) {
  if (layer.modal) for (const menu of open.filter((o) => o.kind === "menu")) menu.onEscape?.();
  place(layer);
  const i = layer.kind ? -1 : open.findIndex((o) => o.kind);
  open.splice(i < 0 ? open.length : i, 0, layer);
}

export function removeLayer(layer: Layer) {
  const i = open.indexOf(layer);
  if (i >= 0) open.splice(i, 1);
}

/** The window in front that covers the main window, if any. */
export function frontModal(): Layer | undefined {
  return open.filter((o) => o.modal).pop();
}

/** Whether `target` may have the focus: it is not behind a window. */
export function reachable(target: Element): boolean {
  const modal = frontModal();
  if (!modal || target.closest(`[${OVER_LAYERS}]`)) return true;
  if (open.slice(open.indexOf(modal)).some((o) => o.el.contains(target))) return true;
  // a window that is just opening takes the focus before it is registered
  const own = target.closest(`[${LAYER}]`);
  return !!own && !open.some((o) => o.el === own);
}

/** The second press of a double click: soon after the first one, in the same place. */
const DOUBLE_MS = 500;
const DOUBLE_PX = 6;

/** Has to see keys and clicks before everything else. Returns the function that ends it. */
export function watchLayers(target: Pick<Window, "addEventListener" | "removeEventListener"> = window): () => void {
  const swallow = (e: Event) => { e.preventDefault(); e.stopImmediatePropagation(); };

  /** in which window each key that is held down was pressed */
  const pressed = new Map<string, Layer | undefined>();
  const code = (e: KeyboardEvent) => e.code || e.key;
  const keydown = (e: KeyboardEvent) => {
    const top = front();
    // the input method uses these itself while a syllable is being composed (WebKit: only the number tells)
    if ((e.isComposing || e.keyCode === 229) && (e.key === "Escape" || e.key === "Enter") && !e.metaKey && !e.ctrlKey) return e.stopImmediatePropagation();
    if (!e.repeat) pressed.set(code(e), top);
    // a key still held down was meant for the window it was pressed in
    else if (pressed.get(code(e)) !== top) return swallow(e);
    if (e.key === "Escape" && top?.onEscape) { swallow(e); top.onEscape(); }
  };
  // a button is pressed by these, and the focus may have moved to another one since keydown
  const keyAfter = (e: KeyboardEvent) => {
    if (pressed.has(code(e)) && pressed.get(code(e)) !== front()) swallow(e);
    if (e.type === "keyup") pressed.delete(code(e));
  };

  let press: { layer: Layer | undefined; at: number; x: number; y: number } | null = null;
  let stray = false;
  const mousedown = (e: MouseEvent) => {
    if (e.button !== 0) return;
    const again = !!press && (e.detail > 1 || (e.timeStamp - press.at < DOUBLE_MS && Math.hypot(e.clientX - press.x, e.clientY - press.y) < DOUBLE_PX));
    // the first press has opened or closed a window: the second one was not meant for what is there now
    stray = again && press!.layer !== front();
    press = { layer: stray ? press!.layer : front(), at: e.timeStamp, x: e.clientX, y: e.clientY };
    if (stray) swallow(e);
  };
  const click = (e: MouseEvent) => { if (stray && e.detail > 0) swallow(e); };

  const focus = (e: FocusEvent) => {
    const el = e.target as Element | null;
    if (el && typeof el.closest === "function" && !reachable(el)) frontModal()?.el.focus({ preventScroll: true });
  };
  const all = { keydown, keypress: keyAfter, keyup: keyAfter, mousedown, click, dblclick: click, focusin: focus };
  for (const [type, f] of Object.entries(all)) target.addEventListener(type, f as EventListener, true);
  return () => { for (const [type, f] of Object.entries(all)) target.removeEventListener(type, f as EventListener, true); };
}
