import { useEffect, useRef } from "react";
import { Icon } from "../../components/Icon";
import { useStore } from "../../store";

const p2 = (n: number) => String(n).padStart(2, "0");
const time = (t: number) => { const d = new Date(t); return `${p2(d.getHours())}:${p2(d.getMinutes())}:${p2(d.getSeconds())}`; };

export function ConsolePanel() {
  const lines = useStore((s) => s.consoleLines);
  const clear = useStore((s) => s.clearConsole);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => { const el = ref.current; if (el) el.scrollTop = el.scrollHeight; }, [lines]);
  return (
    <div style={{ flex: 1, display: "flex", minHeight: 0 }}>
      <div style={{ width: 36, display: "flex", flexDirection: "column", alignItems: "center", paddingTop: 4, borderRight: "1px solid var(--border)" }}>
        <button className="icon-btn" title="Clear All" onClick={clear}><Icon name="trash" /></button>
      </div>
      <div ref={ref} className="mono" style={{ flex: 1, overflow: "auto", padding: "6px 10px", fontSize: 12, lineHeight: 1.55, userSelect: "text", background: "var(--bg)" }}>
        {lines.length === 0 && <div className="muted">Git commands run from this window are shown here.</div>}
        {lines.map((l) => (
          <div key={l.id} style={{ whiteSpace: "pre-wrap", color: l.isError ? "var(--error)" : l.line.startsWith("git ") ? "var(--text)" : "var(--text-muted)" }}>
            {l.line.startsWith("git ") && <span className="muted">{time(l.time)}: </span>}{l.line}
          </div>
        ))}
      </div>
    </div>
  );
}
