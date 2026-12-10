import { useEffect, useMemo, useState } from "react";
import { api, errText } from "../../api/git";
import type { FileChange, StashEntry, StashFile } from "../../api/types";
import { Icon } from "../../components/Icon";
import { Splitter } from "../../components/Splitter";
import { attempt, confirmDialog, useStore } from "../../store";
import { buildTree } from "../commit/buildTree";
import { ChangesTree } from "../commit/ChangesTree";
import { formatDate } from "../log/format";
import { reportOutcome } from "../merge/opActions";

export function StashPanel() {
  const repo = useStore((s) => s.repo)!;
  const version = useStore((s) => s.version);
  const { setStashOpen, openDiff, notify, refresh } = useStore.getState();
  const [list, setList] = useState<StashEntry[]>([]);
  const [sel, setSel] = useState<string | null>(null);
  const [files, setFiles] = useState<StashFile[]>([]);
  const [listH, setListH] = useState(200);

  useEffect(() => { api.stashList(repo).then(setList).catch(() => setList([])); }, [repo, version]);
  const entry = list.find((s) => s.hash === sel) ?? null;
  useEffect(() => {
    setFiles([]);
    if (entry) api.stashFiles(repo, entry.hash).then(setFiles).catch(() => setFiles([]));
  }, [repo, entry?.hash]);

  const untracked = useMemo(() => new Set(files.filter((f) => f.untracked).map((f) => f.change.path)), [files]);
  const tree = useMemo(() => {
    const t = buildTree(files.map((f) => f.change));
    return t.length === 1 ? t[0].children ?? [] : t;
  }, [files]);

  const open = (c: FileChange) => {
    if (!entry) return;
    const u = untracked.has(c.path);
    openDiff({
      title: `${c.path.split("/").pop()} (${entry.reference})`, path: c.path, leftPath: c.origPath ?? c.path,
      leftRev: u ? null : `${entry.hash}^1`, rightRev: u ? `${entry.hash}^3` : entry.hash,
    });
  };

  const apply = async (pop: boolean, target: StashEntry | null = entry) => {
    if (!target) return;
    try {
      const out = await api.stashApply(repo, target.reference, pop);
      reportOutcome(pop ? "Unstash" : "Apply stash", out, pop ? `Popped ${target.reference}` : `Applied ${target.reference}`);
      if (pop) setSel(null);
    } catch (e) { notify("error", pop ? "Pop failed" : "Apply failed", errText(e)); }
    refresh();
  };
  const drop = async (target: StashEntry | null = entry) => {
    if (!target || !await confirmDialog("Drop Stash", `Delete ${target.reference} "${target.message}"? This cannot be undone.`, { okLabel: "Drop", danger: true })) return;
    setSel(null);
    await attempt("Drop failed", () => api.stashDrop(repo, target.reference), `Dropped ${target.reference}`);
  };
  const clear = async () => {
    if (!list.length || !await confirmDialog("Clear Stashes", `Delete all ${list.length} stashes? This cannot be undone.`, { okLabel: "Clear", danger: true })) return;
    setSel(null);
    await attempt("Clear failed", () => api.stashClear(repo), "All stashes deleted");
  };

  return (
    <div style={{ flex: 1, display: "flex", flexDirection: "column", minHeight: 0 }}>
      <div style={{ display: "flex", gap: 2, padding: "0 8px 6px", flexShrink: 0 }}>
        <button className="icon-btn" title="Stash Changes…" onClick={() => setStashOpen(true)}><Icon name="plus" /></button>
        <button className="icon-btn" title="Pop (apply and drop)" disabled={!entry} onClick={() => apply(true)}><Icon name="update" /></button>
        <button className="icon-btn" title="Apply (keep stash)" disabled={!entry} onClick={() => apply(false)}><Icon name="check" /></button>
        <button className="icon-btn" title="Drop" disabled={!entry} onClick={() => drop()}><Icon name="trash" /></button>
        <span style={{ flex: 1 }} />
        <button className="icon-btn" title="Clear All Stashes" disabled={!list.length} onClick={clear}><Icon name="close" /></button>
      </div>
      <div style={{ height: listH, overflow: "auto", flexShrink: 0 }}>
        {list.length === 0 && <div className="muted" style={{ padding: 16, textAlign: "center" }}>No stashes<br /><button className="btn" style={{ marginTop: 10 }} onClick={() => setStashOpen(true)}>Stash Changes…</button></div>}
        {list.map((s) => (
          <div key={s.hash} className={"row" + (s.hash === sel ? " selected focused" : "")} style={{ height: 40, alignItems: "center" }}
            onMouseDown={() => setSel(s.hash)} onDoubleClick={() => apply(true, s)}
            onContextMenu={(e) => {
              e.preventDefault();
              setSel(s.hash);
              useStore.getState().showMenu(e.clientX, e.clientY, [
                { label: "Pop", onClick: () => apply(true, s) },
                { label: "Apply", onClick: () => apply(false, s) },
                { separator: true },
                { label: "Drop…", danger: true, onClick: () => drop(s) },
              ]);
            }}>
            <Icon name="log" size={14} color="var(--text-muted)" />
            <div style={{ minWidth: 0, flex: 1 }}>
              <div className="ellipsis">{s.message || "(no message)"}</div>
              <div className="muted ellipsis" style={{ fontSize: 11 }}>{s.reference} · {s.branch} · {formatDate(s.time)}</div>
            </div>
          </div>
        ))}
      </div>
      <Splitter dir="y" onDrag={(d) => setListH((h) => Math.max(80, Math.min(600, h + d)))} />
      {entry ? <ChangesTree nodes={tree} onOpen={open} emptyText="No files" /> : <div className="muted" style={{ flex: 1, display: "grid", placeItems: "center" }}>Select a stash to see its changes</div>}
    </div>
  );
}
