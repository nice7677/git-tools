import { useEffect, useMemo, useState } from "react";
import { api, errText } from "../../api/git";
import type { ConflictSides } from "../../api/types";
import { Modal } from "../../components/Dialog";
import { Icon } from "../../components/Icon";
import { confirmDialog, useStore } from "../../store";
import { reportResolved, sideLabels } from "./opActions";
import { resolving, useResolving } from "./resolving";

export function ConflictsDialog() {
  const open = useStore((s) => s.conflictsOpen);
  const repo = useStore((s) => s.repo);
  const op = useStore((s) => s.op);
  const merging = useStore((s) => s.mergeFile !== null);
  const changes = useStore((s) => s.changes);
  // derive outside the selector: a selector returning a fresh array re-renders forever
  const files = useMemo(() => changes.filter((c) => c.kind === "Conflicted").map((c) => c.path), [changes]);
  const { setConflictsOpen, setMergeFile, notify, refresh } = useStore.getState();
  const busy = useResolving((s) => s.busy);
  const [sel, setSel] = useState<Set<string>>(new Set());
  const [sides, setSides] = useState<Record<string, ConflictSides>>({});
  useEffect(() => {
    if (!open || !repo) return;
    api.conflictSides(repo).then((l) => setSides(Object.fromEntries(l.map((c) => [c.path, c])))).catch(() => setSides({}));
  }, [open, repo, changes]);

  useEffect(() => { if (open) setSel(new Set(files.slice(0, 1))); /* eslint-disable-next-line react-hooks/exhaustive-deps */ }, [open]);
  useEffect(() => { if (open && files.length === 0) { setConflictsOpen(false); notify("success", "All conflicts resolved"); } /* eslint-disable-next-line react-hooks/exhaustive-deps */ }, [open, files.length]);
  // the merge window takes over while it is open; this dialog comes back when it closes
  if (!open || !repo || merging) return null;
  const labels = sideLabels(op);
  const selected = files.filter((f) => sel.has(f));

  const accept = async (side: "ours" | "theirs") => {
    if (!selected.length || busy) return;
    const name = side === "ours" ? labels.ours : labels.theirs;
    if (!await confirmDialog("Accept " + name, `Resolve ${selected.length} file${selected.length === 1 ? "" : "s"} by taking ${name} entirely?`, { okLabel: "Accept" })) return;
    await resolving(async () => {
      try { reportResolved(await api.acceptSide(repo, selected, side)); } catch (e) { notify("error", "Resolve failed", errText(e)); }
    }, refresh);
  };

  const merge = async () => {
    const f = selected[0];
    if (!f || busy) return;
    try {
      const v = await api.conflictVersions(repo, f);
      if (v.ours === null || v.theirs === null) {
        notify("warning", "Cannot merge", `${f} was deleted on one side. Use Accept ${v.ours === null ? "Theirs" : "Yours"} or Accept ${v.ours === null ? "Yours (delete)" : "Theirs (delete)"}.`);
        return;
      }
      setMergeFile(f);
    } catch (e) { notify("error", "Cannot load conflict", errText(e)); }
  };

  return (
    <Modal title="Conflicts" width={720} onClose={() => setConflictsOpen(false)} footer={<button className="btn" onClick={() => setConflictsOpen(false)}>Close</button>}>
      <div style={{ display: "flex", gap: 12 }}>
        <div style={{ flex: 1, border: "1px solid var(--border)", borderRadius: 6, background: "var(--bg)", minHeight: 240, maxHeight: 420, overflow: "auto" }}>
          <div className="row muted" style={{ fontSize: 12, borderBottom: "1px solid var(--border)" }}>
            <span style={{ flex: 1 }}>Name</span><span style={{ width: 150 }}>{labels.ours}</span><span style={{ width: 150 }}>{labels.theirs}</span>
          </div>
          {files.map((f) => (
            <div key={f} className={"row" + (sel.has(f) ? " selected focused" : "")}
              onMouseDown={(e) => {
                const s = new Set(e.metaKey || e.ctrlKey ? sel : []);
                if (s.has(f) && (e.metaKey || e.ctrlKey)) s.delete(f); else s.add(f);
                setSel(s);
              }}
              onDoubleClick={() => { setSel(new Set([f])); setTimeout(merge, 0); }}>
              <Icon name="file" size={14} color="var(--icon-muted)" />
              <span className="ellipsis k-conflicted" style={{ flex: 1 }} title={f}>{f}</span>
              <span className={sides[f]?.ours === "Deleted" ? "k-deleted" : "muted"} style={{ width: 150 }}>{sides[f]?.ours ?? "Modified"}</span>
              <span className={sides[f]?.theirs === "Deleted" ? "k-deleted" : "muted"} style={{ width: 150 }}>{sides[f]?.theirs ?? "Modified"}</span>
            </div>
          ))}
        </div>
        <div style={{ display: "flex", flexDirection: "column", gap: 8, width: 150 }}>
          <button className="btn" disabled={!selected.length || busy} onClick={() => accept("ours")}>Accept Yours</button>
          <button className="btn" disabled={!selected.length || busy} onClick={() => accept("theirs")}>Accept Theirs</button>
          <button className="btn primary" disabled={busy || selected.length !== 1 || sides[selected[0]]?.ours === "Deleted" || sides[selected[0]]?.theirs === "Deleted"}
            title={selected.length === 1 && (sides[selected[0]]?.ours === "Deleted" || sides[selected[0]]?.theirs === "Deleted") ? "Deleted on one side — accept a side instead" : undefined}
            onClick={merge}>Merge…</button>
        </div>
      </div>
    </Modal>
  );
}
