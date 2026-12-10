import { useEffect, useMemo, useState } from "react";
import { errText } from "../../api/git";
import { historyApi, type FileRevision } from "../../api/history";
import type { DiffRequest } from "../../api/types";
import { Icon } from "../../components/Icon";
import { Splitter } from "../../components/Splitter";
import { useStore } from "../../store";
import { DiffView } from "../diff/DiffView";
import { CommitList } from "./CommitList";
import { renamedFrom, revisionDiff } from "./requests";

const HISTORY_LIMIT = 5000;

/** "History: <file>" editor tab — commits that touched the file (following renames) and the selected revision's diff. */
export function FileHistoryView({ req }: { req: DiffRequest }) {
  const repo = useStore((s) => s.repo)!;
  const refsVersion = useStore((s) => s.refsVersion);
  const [revs, setRevs] = useState<FileRevision[] | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [topH, setTopH] = useState(220);
  const [reload, setReload] = useState(0);

  useEffect(() => {
    let alive = true;
    setErr(null);
    historyApi.fileHistory(repo, req.path, HISTORY_LIMIT)
      .then((r) => {
        if (!alive) return;
        setRevs(r);
        setSelected((s) => (s && r.some((x) => x.commit.hash === s) ? s : r[0]?.commit.hash ?? null));
      })
      .catch((e) => { if (alive) setErr(errText(e)); });
    return () => { alive = false; };
  }, [repo, req.path, refsVersion, reload]);

  const sel = useMemo(() => revs?.find((r) => r.commit.hash === selected) ?? null, [revs, selected]);
  const diffReq = useMemo(() => (sel ? revisionDiff(sel) : null), [sel]);

  const menu = (e: React.MouseEvent, r: FileRevision) => {
    e.preventDefault();
    const { showMenu, openDiff, selectInLog, notify } = useStore.getState();
    showMenu(e.clientX, e.clientY, [
      { label: "Show Diff", onClick: () => openDiff(revisionDiff(r)) },
      { label: "Copy Revision Number", onClick: () => { navigator.clipboard.writeText(r.commit.hash); notify("info", "Revision number copied", r.commit.hash); } },
      { label: "Select in Log", onClick: () => selectInLog(r.commit.hash) },
    ]);
  };

  return (
    <div style={{ flex: 1, display: "flex", flexDirection: "column", minHeight: 0 }}>
      <div style={{ height: 30, display: "flex", alignItems: "center", gap: 6, padding: "0 8px", borderBottom: "1px solid var(--border)", background: "var(--panel)", flexShrink: 0 }}>
        <Icon name="log" size={14} />
        <span className="ellipsis" title={req.path}>{req.path}</span>
        {revs && <span className="muted">· {revs.length} revision{revs.length === 1 ? "" : "s"}</span>}
        <button className="icon-btn" title="Refresh" style={{ marginLeft: "auto" }} onClick={() => setReload((n) => n + 1)}><Icon name="refresh" /></button>
      </div>
      <div style={{ height: topH, display: "flex", flexDirection: "column", minHeight: 0, flexShrink: 0 }}>
        {err ? <div style={{ padding: 12, color: "var(--error)" }}>{err}</div>
          : revs === null ? <div className="muted" style={{ padding: 12 }}>Loading…</div>
          : <CommitList rows={revs} commitOf={(r) => r.commit} selected={selected} onSelect={setSelected}
              onOpen={(r) => useStore.getState().openDiff(revisionDiff(r))} onContextMenu={menu}
              emptyText="No history for this file"
              extra={(r) => {
                const p = renamedFrom(r, req.path);
                return p ? <span className="muted ellipsis" style={{ flexShrink: 2, minWidth: 30 }} title={p}>{p}</span> : null;
              }} />}
      </div>
      <Splitter dir="y" onDrag={(d) => setTopH((h) => Math.max(60, Math.min(1600, h + d)))} />
      <div style={{ flex: 1, display: "flex", flexDirection: "column", minHeight: 0, borderTop: "1px solid var(--border)" }}>
        {diffReq ? <DiffView key={`${diffReq.rightRev}|${diffReq.path}`} req={diffReq} />
          : <div className="muted" style={{ flex: 1, display: "grid", placeItems: "center" }}>{revs?.length ? "Select a revision" : ""}</div>}
      </div>
    </div>
  );
}
