import { RefObject, useLayoutEffect, useRef } from "react";
import { frontModal, type Layer, pushLayer, reachable, removeLayer } from "./layers";

/** Registers the element of `ref` as the front layer for as long as `open` holds. It needs the LAYER attribute. */
export function useLayer(ref: RefObject<HTMLElement | null>, { open = true, modal, onEscape }: { open?: boolean; modal: boolean; onEscape?: () => void }) {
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
    const layer: Layer = { el, modal, onEscape: closable ? () => escape.current?.() : undefined };
    el.style.zIndex = String(pushLayer(layer));
    if (modal && !el.contains(document.activeElement)) el.focus({ preventScroll: true });
    const back = before.current;
    return () => {
      removeLayer(layer);
      // once it is gone, and unless something else has taken the focus
      if (modal) queueMicrotask(() => {
        if (el.isConnected || (document.activeElement && document.activeElement !== document.body)) return;
        if (back instanceof HTMLElement && back !== document.body && back.isConnected && reachable(back)) back.focus({ preventScroll: true });
        else frontModal()?.el.focus({ preventScroll: true });
      });
    };
  }, [ref, open, modal, closable]);
}
