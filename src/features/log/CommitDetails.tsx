import { useEffect, useMemo, useState } from "react";
import { api, errText } from "../../api/git";
import type { CommitInfo, FileChange } from "../../api/types";
import { useStore } from "../../store";
import { buildTree } from "../commit/buildTree";
import { ChangesTree } from "../commit/ChangesTree";
import { commitDiff } from "../diff/requests";
import { formatFullDate } from "./format";
import { RefBadge } from "./RefBadge";
import { ext, extraItems } from "../../extensions";

export function CommitDetails({ commit }: { commit: CommitInfo | null }) {
  const repo = useStore((s) => s.repo)!;
  const openDiff = useStore((s) => s.openDiff);
  const [files, setFiles] = useState<FileChange[] | null>(null);
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    setFiles(null); setErr(null);
    if (!commit) return;
    let alive = true;
    api.commitFiles(repo, commit.hash).then((f) => alive && setFiles(f)).catch((e) => alive && setErr(errText(e)));
    return () => { alive = false; };
  }, [repo, commit?.hash]);

  const tree = useMemo(() => {
    const nodes = buildTree(files ?? []);
    return nodes.length === 1 ? nodes[0].children ?? [] : nodes;
  }, [files]);

  if (!commit) return <div className="muted" style={{ flex: 1, display: "grid", placeItems: "center" }}>Select commit to view changes</div>;
  const parent = commit.parents[0] ?? null;
  return (
    <div style={{ flex: 1, display: "flex", flexDirection: "column", minHeight: 0 }}>
      <div style={{ flex: 1, minHeight: 80, display: "flex", flexDirection: "column", borderBottom: "1px solid var(--border)" }}>
        {err ? <div style={{ padding: 10, color: "var(--error)" }}>{err}</div>
          : files === null ? <div className="muted" style={{ padding: 10 }}>Loading…</div>
          : <ChangesTree nodes={tree} onOpen={(c) => openDiff(commitDiff(c, commit.hash, parent))} emptyText="No changes in this commit"
              onContextMenu={(e, items) => {
                e.preventDefault();
                useStore.getState().showMenu(e.clientX, e.clientY, [
                  { label: "Show Diff", disabled: items.length !== 1, onClick: () => openDiff(commitDiff(items[0], commit.hash, parent)) },
                  { label: "Copy Path", onClick: () => navigator.clipboard.writeText(items.map((c) => c.path).join("\n")) },
                  ...extraItems(ext.commitFileMenu, items, commit),
                ]);
              }} />}
      </div>
      <div style={{ flex: 1, minHeight: 80, overflow: "auto", padding: "10px 12px", userSelect: "text", lineHeight: 1.5 }}>
        <div style={{ fontWeight: 600, whiteSpace: "pre-wrap", marginBottom: 6 }}>{commit.subject}</div>
        {commit.body && <div style={{ whiteSpace: "pre-wrap", marginBottom: 10 }}>{commit.body}</div>}
        <div className="muted mono" style={{ fontSize: 12 }}>{commit.hash.slice(0, 8)} {commit.authorName} &lt;{commit.authorEmail}&gt; on {formatFullDate(commit.authorTime)}</div>
        {commit.parents.length > 1 && <div className="muted mono" style={{ fontSize: 12 }}>Merge of {commit.parents.map((p) => p.slice(0, 8)).join(", ")}</div>}
        {commit.refs.length > 0 && <div style={{ display: "flex", gap: 10, flexWrap: "wrap", marginTop: 8 }}>{commit.refs.map((r) => <RefBadge key={r.kind + r.name} r={r} />)}</div>}
      </div>
    </div>
  );
}
