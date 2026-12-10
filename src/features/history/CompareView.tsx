import { useEffect, useMemo, useState } from "react";
import { errText } from "../../api/git";
import { historyApi, type BranchComparison } from "../../api/history";
import type { CommitInfo, DiffRequest } from "../../api/types";
import { Icon } from "../../components/Icon";
import { Splitter } from "../../components/Splitter";
import { useStore } from "../../store";
import { buildTree } from "../commit/buildTree";
import { ChangesTree } from "../commit/ChangesTree";
import { CommitList } from "./CommitList";
import { compareFileDiff } from "./requests";

const commitMenu = (e: React.MouseEvent, c: CommitInfo) => {
  e.preventDefault();
  const { showMenu, selectInLog, notify } = useStore.getState();
  showMenu(e.clientX, e.clientY, [
    { label: "Select in Log", onClick: () => selectInLog(c.hash) },
    { label: "Copy Revision Number", onClick: () => { navigator.clipboard.writeText(c.hash); notify("info", "Revision number copied", c.hash); } },
  ]);
};

function Section({ title, commits, selected, onSelect }: { title: string; commits: CommitInfo[]; selected: string | null; onSelect: (h: string) => void }) {
  return (
    <>
      <div className="panel-header" style={{ fontWeight: 400, height: 28, borderBottom: "1px solid var(--border)" }}>
        <span className="ellipsis">{title}</span><span className="muted">({commits.length})</span>
      </div>
      <CommitList rows={commits} commitOf={(c) => c} selected={selected} onSelect={onSelect}
        onOpen={(c) => useStore.getState().selectInLog(c.hash)} onContextMenu={commitMenu} emptyText="No commits" />
    </>
  );
}

/** "Compare: <current> ↔ <other>" editor tab: commits only on each side, and files differing between the tips. */
export function CompareView({ req }: { req: DiffRequest }) {
  const a = req.data?.a ?? "";
  const b = req.data?.b ?? "";
  const repo = useStore((s) => s.repo)!;
  const refsVersion = useStore((s) => s.refsVersion);
  const [data, setData] = useState<BranchComparison | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [tab, setTab] = useState<"commits" | "files">("commits");
  const [selected, setSelected] = useState<string | null>(null);
  const [topH, setTopH] = useState(240);
  const [reload, setReload] = useState(0);

  useEffect(() => {
    let alive = true;
    setErr(null);
    historyApi.compareBranches(repo, a, b)
      .then((d) => { if (alive) setData(d); })
      .catch((e) => { if (alive) { setData(null); setErr(errText(e)); } });
    return () => { alive = false; };
  }, [repo, a, b, refsVersion, reload]);

  const tree = useMemo(() => {
    const nodes = buildTree(data?.files ?? []);
    return nodes.length === 1 ? nodes[0].children ?? [] : nodes;
  }, [data]);

  const openFile = useStore((s) => s.openDiff);

  let body: React.ReactNode;
  if (err) body = <div style={{ padding: 12, color: "var(--error)" }}>{err}</div>;
  else if (!data) body = <div className="muted" style={{ padding: 12 }}>Loading…</div>;
  else if (tab === "commits") {
    body = (
      <>
        <div style={{ height: topH, display: "flex", flexDirection: "column", minHeight: 0, flexShrink: 0 }}>
          <Section title={`In ${b}, not in ${a}`} commits={data.onlyInB} selected={selected} onSelect={setSelected} />
        </div>
        <Splitter dir="y" onDrag={(d) => setTopH((h) => Math.max(60, Math.min(1600, h + d)))} />
        <div style={{ flex: 1, display: "flex", flexDirection: "column", minHeight: 0, borderTop: "1px solid var(--border)" }}>
          <Section title={`In ${a}, not in ${b}`} commits={data.onlyInA} selected={selected} onSelect={setSelected} />
        </div>
      </>
    );
  } else {
    body = (
      <ChangesTree nodes={tree} emptyText="No differences between the branches"
        onOpen={(c) => openFile(compareFileDiff(c, a, b))}
        onContextMenu={(e, items) => {
          e.preventDefault();
          useStore.getState().showMenu(e.clientX, e.clientY, [
            { label: "Show Diff", disabled: items.length !== 1, onClick: () => openFile(compareFileDiff(items[0], a, b)) },
            { label: "Copy Path", disabled: !items.length, onClick: () => navigator.clipboard.writeText(items.map((c) => c.path).join("\n")) },
          ]);
        }} />
    );
  }

  return (
    <div style={{ flex: 1, display: "flex", flexDirection: "column", minHeight: 0 }}>
      <div style={{ display: "flex", alignItems: "center", gap: 8, padding: "0 8px", borderBottom: "1px solid var(--border)", background: "var(--panel)", flexShrink: 0 }}>
        <div className="tabs">
          <div className={"tab" + (tab === "commits" ? " active" : "")} onClick={() => setTab("commits")}>
            Commits{data ? ` (${data.onlyInA.length + data.onlyInB.length})` : ""}
          </div>
          <div className={"tab" + (tab === "files" ? " active" : "")} onClick={() => setTab("files")}>
            Files{data ? ` (${data.files.length})` : ""}
          </div>
        </div>
        <span className="muted ellipsis" style={{ marginLeft: "auto" }} title={`${a} ↔ ${b}`}>{a} ↔ {b}</span>
        <button className="icon-btn" title="Refresh" onClick={() => setReload((n) => n + 1)}><Icon name="refresh" /></button>
      </div>
      <div style={{ flex: 1, display: "flex", flexDirection: "column", minHeight: 0 }}>{body}</div>
    </div>
  );
}
