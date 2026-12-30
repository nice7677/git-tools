/**
 * The windows and menus that are open over the main window. The one opened last is in front,
 * and only it gets the keys.
 */
export interface Layer {
  /** its outermost element */
  el: HTMLElement;
  /** covers everything behind it: neither focus nor shortcuts may get there */
  modal: boolean;
  /** without it Escape is left to what has the focus */
  onEscape?: () => void;
}

/** Below the notifications (980), which are always visible. */
const BASE = 900;
/** Marks the outermost element of every layer. */
export const LAYER = "data-layer";
/** Marks what stays usable over every layer. */
export const OVER_LAYERS = "data-over-layers";

const open: { layer: Layer; z: number }[] = [];
const front = () => open[open.length - 1]?.layer;

/** Puts a layer in front of all others and returns its z-index. */
export function pushLayer(layer: Layer): number {
  const z = (open[open.length - 1]?.z ?? BASE) + 1;
  open.push({ layer, z });
  return z;
}

export function removeLayer(layer: Layer) {
  const i = open.findIndex((o) => o.layer === layer);
  if (i >= 0) open.splice(i, 1);
}

/** The window in front that covers the main window, if any. */
export function frontModal(): Layer | undefined {
  return open.filter((o) => o.layer.modal).pop()?.layer;
}

/** Whether `target` may have the focus: it is not behind a window. */
export function reachable(target: Element): boolean {
  const modal = frontModal();
  if (!modal || target.closest(`[${OVER_LAYERS}]`)) return true;
  if (open.slice(open.findIndex((o) => o.layer === modal)).some((o) => o.layer.el.contains(target))) return true;
  // a window that is just opening takes the focus before it is registered
  const own = target.closest(`[${LAYER}]`);
  return !!own && !open.some((o) => o.layer.el === own);
}

/** Has to see the keys before everything else. Returns the function that ends it. */
export function watchLayers(target: Pick<Window, "addEventListener" | "removeEventListener"> = window): () => void {
  let pressedIn: Layer | undefined;
  const swallow = (e: Event) => { e.preventDefault(); e.stopImmediatePropagation(); };
  const key = (e: KeyboardEvent) => {
    const top = front();
    if (!e.repeat) pressedIn = top;
    // a key still held down was meant for the window it was pressed in
    else if (pressedIn !== top) return swallow(e);
    if (e.key === "Escape" && top?.onEscape) { swallow(e); top.onEscape(); }
  };
  const focus = (e: FocusEvent) => {
    const el = e.target as Element | null;
    if (el && typeof el.closest === "function" && !reachable(el)) frontModal()?.el.focus({ preventScroll: true });
  };
  target.addEventListener("keydown", key as EventListener, true);
  target.addEventListener("focusin", focus as EventListener, true);
  return () => {
    target.removeEventListener("keydown", key as EventListener, true);
    target.removeEventListener("focusin", focus as EventListener, true);
  };
}
