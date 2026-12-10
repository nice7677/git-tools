import { Icon } from "../../components/Icon";
import { useStore } from "../../store";
import { abortOp, continueOp, opTitle, skipOp } from "./opActions";

export function OpBanner() {
  const op = useStore((s) => s.op);
  const conflicts = useStore((s) => s.changes.filter((c) => c.kind === "Conflicted").length);
  const setConflictsOpen = useStore((s) => s.setConflictsOpen);
  if (!op) return null;
  return (
    <div style={{ margin: "0 8px 6px", padding: "8px 10px", borderRadius: 6, background: "rgba(224,176,92,.12)", border: "1px solid rgba(224,176,92,.35)" }}>
      <div style={{ display: "flex", alignItems: "center", gap: 6, marginBottom: 6 }}>
        <Icon name="warning" color="var(--warning)" />
        <span className="ellipsis" style={{ fontWeight: 600 }} title={opTitle(op)}>{opTitle(op)}</span>
      </div>
      <div className="muted" style={{ fontSize: 12, marginBottom: 8 }}>
        {conflicts > 0 ? `${conflicts} file${conflicts === 1 ? "" : "s"} with conflicts` : op.kind === "Merge" ? "All conflicts resolved — commit to finish the merge" : "All conflicts resolved"}
      </div>
      <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
        {conflicts > 0 && <button className="btn primary" onClick={() => setConflictsOpen(true)}>Resolve…</button>}
        {op.kind !== "Merge" && <button className="btn" disabled={conflicts > 0} onClick={() => continueOp(op)}>Continue</button>}
        {op.kind !== "Merge" && <button className="btn" onClick={() => skipOp(op)}>Skip</button>}
        <button className="btn" onClick={() => abortOp(op)}>Abort</button>
      </div>
    </div>
  );
}
