import { ReactNode, useEffect, useRef, useState } from "react";
import { useStore } from "../store";
import { useLayer } from "./useLayer";

export function Modal({ title, children, footer, onClose, width = 460, question }: { title: string; children: ReactNode; footer: ReactNode; onClose: () => void; width?: number; question?: boolean }) {
  const layer = useRef<HTMLDivElement>(null);
  useLayer(layer, { modal: true, kind: question ? "question" : undefined, onEscape: onClose });
  return (
    <div ref={layer} data-layer tabIndex={-1} style={{ position: "fixed", inset: 0, background: "var(--overlay)", display: "grid", placeItems: "center", outline: "none" }}
      onMouseDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div role="dialog" style={{ width, maxWidth: "calc(100vw - 40px)", maxHeight: "calc(100vh - 60px)", display: "flex", flexDirection: "column",
        background: "var(--panel)", border: "1px solid var(--border-strong)", borderRadius: 10, boxShadow: "0 16px 48px var(--shadow)" }}>
        <div style={{ padding: "12px 16px 4px", fontWeight: 600 }}>{title}</div>
        <div style={{ padding: "8px 16px", overflow: "auto", flex: 1, minHeight: 0 }}>{children}</div>
        <div style={{ padding: "10px 16px 14px", display: "flex", justifyContent: "flex-end", gap: 8 }}>{footer}</div>
      </div>
    </div>
  );
}

export function DialogHost() {
  const d = useStore((s) => s.dialog);
  const [value, setValue] = useState("");
  const [checked, setChecked] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (d) { setValue(d.initial ?? ""); setChecked(d.checkedDefault ?? false); setTimeout(() => { inputRef.current?.focus(); inputRef.current?.select(); }, 0); }
  }, [d]);
  if (!d) return null;
  const finish = (ok: boolean) => { useStore.setState({ dialog: null }); d.resolve({ ok, value: value.trim(), checked }); };
  const okDisabled = d.kind === "prompt" && !value.trim();
  return (
    <Modal question title={d.title} onClose={() => finish(false)} footer={<>
      <button className="btn" onClick={() => finish(false)}>Cancel</button>
      <button className="btn primary" disabled={okDisabled} autoFocus={d.kind === "confirm"}
        style={d.danger ? { background: "var(--error)", borderColor: "var(--error)" } : undefined} onClick={() => finish(true)}>{d.okLabel ?? "OK"}</button>
    </>}>
      {d.message && <div style={{ whiteSpace: "pre-wrap", marginBottom: d.kind === "prompt" ? 8 : 0, lineHeight: 1.5 }}>{d.message}</div>}
      {d.kind === "prompt" && (
        <input ref={inputRef} value={value} onChange={(e) => setValue(e.target.value)} style={{ width: "100%", height: 28, padding: "0 8px" }}
          onKeyDown={(e) => { if (e.key === "Enter" && !okDisabled) finish(true); }} />
      )}
      {d.checkbox && (
        <label style={{ display: "flex", alignItems: "center", gap: 6, marginTop: 10 }}>
          <input type="checkbox" checked={checked} onChange={(e) => setChecked(e.target.checked)} /> {d.checkbox}
        </label>
      )}
    </Modal>
  );
}
