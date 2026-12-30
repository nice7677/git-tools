import { RefObject, useLayoutEffect, useRef } from "react";
import { frontModal, type Layer, pushLayer, reachable, removeLayer } from "./layers";

/** Registers the element of `ref` as a layer for as long as `open` holds. It needs the LAYER attribute. */
export function useLayer(ref: RefObject<HTMLElement | null>, { open = true, modal, kind, onEscape }: { open?: boolean } & Omit<Layer, "el">) {
  const escape = useRef(onEscape);
  // where the focus was before this opened: read while rendering, as autoFocus comes before the effects
  const before = useRef<Element | null>(null);
  if (!open) before.current = null;
  else if (!before.current) before.current = document.activeElement;
  const closable = !!onEscape;

  useLayoutEffect(() => { escape.current = onEscape; });
  useLayoutEffect(() => {
    const el = ref.current;
    if (!open || !el) return;
    const layer: Layer = { el, modal, kind, onEscape: closable ? () => escape.current?.() : undefined };
    pushLayer(layer);
    const back = before.current;
    const front = frontModal();
    if (modal && front && !front.el.contains(document.activeElement)) {
      // behind a question: the focus stays there
      if (front !== layer && back instanceof HTMLElement && front.el.contains(back)) back.focus({ preventScroll: true });
      else front.el.focus({ preventScroll: true });
    }
    return () => {
      removeLayer(layer);
      // once it is gone, and unless something else has taken the focus
      if (modal) queueMicrotask(() => {
        if (el.isConnected || (document.activeElement && document.activeElement !== document.body)) return;
        if (back instanceof HTMLElement && back !== document.body && back.isConnected && reachable(back)) back.focus({ preventScroll: true });
        else frontModal()?.el.focus({ preventScroll: true });
      });
    };
  }, [ref, open, modal, kind, closable]);
}
