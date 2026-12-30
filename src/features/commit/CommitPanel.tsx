import { useEffect, useMemo, useRef, useState } from "react";
import { api } from "../../api/git";
import type { FileChange } from "../../api/types";
import { Icon } from "../../components/Icon";
import { Splitter } from "../../components/Splitter";
import { attempt, confirmDialog, modKey, useStore } from "../../store";
import { annotateRequest, localDiff } from "../diff/requests";
import { StashPanel } from "../stash/StashPanel";
import { buildTree } from "./buildTree";
import { ChangesTree } from "./ChangesTree";
import { OpBanner } from "../merge/OpBanner";
import { ext, extraItems } from "../../extensions";
import { partialApi } from "../../api/partial";
import { usePartial } from "../partial/store";
import { hunksSignature, toPartialSelection } from "../partial/selection";

export function CommitPanel() {
  const repo = useStore((s) => s.repo)!;
  const changes = useStore((s) => s.changes);
  const head = useStore((s) => s.head);
  const commitFocus = useStore((s) => s.commitFocus);
  const op = useStore((s) => s.op);
  const leftTab = useStore((s) => s.leftTab);
  const setLeftTab = useStore((s) => s.setLeftTab);
  const { openDiff, showMenu, refresh, notify, setPushOpen } = useStore.getState();

  // file checkboxes and partial (chunk / line) selections are shared with the diff viewer
  const checked = usePartial((s) => s.checked);
  const selections = usePartial((s) => s.selections);
  const partial = useMemo(() => new Set(Object.keys(selections)), [selections]);
  const [message, setMessage] = useState("");
  const [amend, setAmend] = useState(false);
  const amendLoaded = useRef<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [msgH, setMsgH] = useState(120);
  const [selection, setSelection] = useState<FileChange[]>([]);
  const [expandSignal, setExpandSignal] = useState({ expand: true, n: 0 });
  const msgRef = useRef<HTMLTextAreaElement>(null);

  // keep checkbox state across refreshes; new tracked changes start checked, unversioned unchecked
  useEffect(() => { usePartial.getState().syncChanges(changes); }, [changes]);

  useEffect(() => { if (commitFocus) msgRef.current?.focus(); }, [commitFocus]);

  // merge / cherry-pick / revert: prefill the message git prepared
  useEffect(() => {
    if (!op || op.kind === "Rebase") return;
    api.mergeMessage(repo).then((m) => { if (m) setMessage((cur) => (cur.trim() ? cur : m)); }).catch(() => {});
  }, [op?.kind, op?.otherLabel, repo]);

  const tree = useMemo(() => buildTree(changes), [changes]);
  const hasCommits = head?.hasCommits ?? false;

  const onCheck = (paths: string[], v: boolean) => usePartial.getState().setChecked(paths, v);

  const toggleAmend = async (v: boolean) => {
    setAmend(v);
    if (v) {
      if (!message.trim()) {
        const last = await api.lastCommitMessage(repo).catch(() => null);
        if (last) { setMessage(last); amendLoaded.current = last; }
      }
    } else if (amendLoaded.current !== null && message === amendLoaded.current) {
      setMessage("");
      amendLoaded.current = null;
    }
  };

  const doCommit = async (andPush: boolean) => {
    const paths = changes.filter((c) => checked.has(c.path)).map((c) => c.path);
    // an operation that leaves our side as it is has nothing to select, but is still to be finished;
    // the backend refuses if anything would be committed that is not selected
    const onlyFinish = !paths.length && !!op && op.kind !== "Rebase" && !changes.some((c) => c.kind === "Conflicted");
    if (!paths.length && !amend && !onlyFinish) { notify("warning", "No changes selected for commit"); return; }
    if (!message.trim()) { notify("warning", "Specify commit message"); msgRef.current?.focus(); return; }
    const subject = message.trim().split("\n")[0];
    const done = onlyFinish ? `Committed: ${subject}` : `${paths.length} file${paths.length === 1 ? "" : "s"} committed: ${subject}`;
    const { selections: sel, sigs } = usePartial.getState();
    const partialPaths = paths.filter((p) => sel[p]);
    setBusy(true);
    let ok: boolean;
    if (partialPaths.length && op) {
      notify("warning", "Selected changes cannot be committed now", `Not supported while a ${op.kind === "CherryPick" ? "cherry-pick" : op.kind.toLowerCase()} is in progress; whole files are committed.`);
      ok = await attempt("Commit failed", () => api.commit(repo, message, paths, amend), done);
    } else if (partialPaths.length) {
      // the selection refers to hunk/line indexes: refuse if the file changed since it was made
      const stale: string[] = [];
      for (const p of partialPaths) {
        const hunks = await partialApi.fileHunks(repo, p).catch(() => null);
        if (!hunks || hunksSignature(hunks) !== sigs[p]) stale.push(p);
      }
      if (stale.length) {
        usePartial.getState().setChecked(stale, false);
        notify("warning", "Changes were modified since they were selected", `Select the changes to commit again:\n${stale.join("\n")}`);
        setBusy(false);
        return;
      }
      ok = await attempt("Commit failed",
        () => partialApi.commitPartial(repo, message, amend, paths.filter((p) => !sel[p]), partialPaths.map((p) => toPartialSelection(p, sel[p]))), done);
    } else {
      ok = await attempt("Commit failed", () => api.commit(repo, message, paths, amend), done);
    }
    setBusy(false);
    if (ok) {
      usePartial.getState().clearSelections();
      setMessage("");
      setAmend(false);
      amendLoaded.current = null;
      if (andPush) setPushOpen(true);
    }
  };

  const rollback = async (items: FileChange[]) => {
    const list = items.filter((c) => c.kind !== "Unversioned");
    if (!list.length) return;
    const names = list.slice(0, 10).map((c) => "  " + c.path).join("\n") + (list.length > 10 ? `\n  … and ${list.length - 10} more` : "");
    if (!await confirmDialog("Rollback Changes", `Rollback ${list.length} file${list.length === 1 ? "" : "s"}? Local changes will be lost.\n\n${names}`, { okLabel: "Rollback", danger: true })) return;
    await attempt("Rollback failed", () => api.rollback(repo, list));
  };

  const deleteFiles = async (items: FileChange[]) => {
    const list = items.filter((c) => c.kind === "Unversioned");
    if (!list.length) return;
    if (!await confirmDialog("Delete", `Delete ${list.length} unversioned file${list.length === 1 ? "" : "s"} from disk?`, { okLabel: "Delete", danger: true })) return;
    await attempt("Delete failed", () => api.deleteUnversioned(repo, list.map((c) => c.path)));
  };

  const menu = (e: React.MouseEvent, items: FileChange[]) => {
    const unversioned = items.filter((c) => c.kind === "Unversioned");
    const tracked = items.filter((c) => c.kind !== "Unversioned");
    const conflicted = items.filter((c) => c.kind === "Conflicted");
    showMenu(e.clientX, e.clientY, [
      ...(conflicted.length ? [{ label: "Resolve Conflicts…", onClick: () => useStore.getState().setConflictsOpen(true) }, { separator: true }] : []),
      { label: "Show Diff", shortcut: `${modKey}D`, disabled: items.length !== 1, onClick: () => openDiff(localDiff(items[0], hasCommits)) },
      { label: "Annotate with Git Blame", disabled: items.length !== 1 || !hasCommits || items[0].kind === "Unversioned" || items[0].kind === "Added" || items[0].kind === "Deleted",
        onClick: () => openDiff(annotateRequest(items[0].path)) },
      { separator: true },
      { label: "Rollback…", shortcut: `${modKey}⌥Z`.replace("Ctrl+⌥", "Ctrl+Alt+"), disabled: !tracked.length, onClick: () => rollback(tracked) },
      { label: "Add to VCS", disabled: !unversioned.length, onClick: () => attempt("Add failed", () => api.addToVcs(repo, unversioned.map((c) => c.path))) },
      { label: "Delete…", danger: true, disabled: !unversioned.length, onClick: () => deleteFiles(unversioned) },
      { separator: true },
      { label: "Stash Changes…", disabled: !hasCommits, onClick: () => useStore.getState().setStashOpen(true) },
      { separator: true },
      { label: "Copy Path", disabled: !items.length, onClick: () => navigator.clipboard.writeText(items.map((c) => c.path).join("\n")) },
      { label: "Refresh", onClick: () => refresh() },
      ...extraItems(ext.localFileMenu, items),
    ]);
  };

  const checkedCount = changes.filter((c) => checked.has(c.path)).length;

  return (
    <div style={{ display: "flex", flexDirection: "column", flex: 1, minHeight: 0 }}
      onKeyDown={(e) => {
        const mod = e.metaKey || e.ctrlKey;
        if (mod && e.key.toLowerCase() === "d" && selection.length === 1) { e.preventDefault(); openDiff(localDiff(selection[0], hasCommits)); }
        if (mod && e.altKey && e.key.toLowerCase() === "z") { e.preventDefault(); rollback(selection); }
      }}>
      <div className="panel-header" style={{ gap: 8 }}>
        <div className="tabs" style={{ flex: 1 }}>
          <div className={"tab" + (leftTab === "commit" ? " active" : "")} onClick={() => setLeftTab("commit")}>Commit</div>
          <div className={"tab" + (leftTab === "stash" ? " active" : "")} onClick={() => setLeftTab("stash")}>Stash</div>
        </div>
        {leftTab === "commit" && <>
        <button className="icon-btn" title="Refresh" onClick={() => refresh()}><Icon name="refresh" /></button>
        <button className="icon-btn" title="Rollback…" disabled={!selection.some((c) => c.kind !== "Unversioned")} onClick={() => rollback(selection)}><Icon name="rollback" /></button>
        <button className="icon-btn" title={`Show Diff (${modKey}D)`} disabled={selection.length !== 1} onClick={() => openDiff(localDiff(selection[0], hasCommits))}><Icon name="diff" /></button>
        <button className="icon-btn" title="Expand All" onClick={() => setExpandSignal((s) => ({ expand: true, n: s.n + 1 }))}><Icon name="expandAll" /></button>
        <button className="icon-btn" title="Collapse All" onClick={() => setExpandSignal((s) => ({ expand: false, n: s.n + 1 }))}><Icon name="collapseAll" /></button>
        </>}
      </div>
      {leftTab === "stash" ? <StashPanel /> : <>
      <OpBanner />
      <ChangesTree nodes={tree} checked={checked} partial={partial} onCheck={onCheck}
        onOpen={(c) => (c.kind === "Conflicted" ? useStore.getState().setConflictsOpen(true) : openDiff(localDiff(c, hasCommits)))}
        onSelectionChange={setSelection} onContextMenu={menu} emptyText="No changes" expandSignal={expandSignal} />
      <Splitter dir="y" onDrag={(d) => setMsgH((h) => Math.max(60, Math.min(500, h - d)))} />
      <div style={{ padding: 8, display: "flex", flexDirection: "column", gap: 8, flexShrink: 0 }}>
        <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
          <label style={{ display: "flex", alignItems: "center", gap: 5 }} title="Amend the last commit">
            <input type="checkbox" checked={amend} disabled={!hasCommits} onChange={(e) => toggleAmend(e.target.checked)} style={{ margin: 0, accentColor: "var(--accent)" }} />
            Amend
          </label>
          <span className="muted" style={{ marginLeft: "auto" }}>{checkedCount} of {changes.length} selected</span>
        </div>
        <textarea ref={msgRef} value={message} onChange={(e) => setMessage(e.target.value)} placeholder="Commit Message" spellCheck={false}
          onKeyDown={(e) => { if ((e.metaKey || e.ctrlKey) && e.key === "Enter") { e.preventDefault(); doCommit(false); } }}
          style={{ height: msgH, resize: "none", padding: 8, fontFamily: "var(--font-ui)", lineHeight: 1.45 }} />
        <div style={{ display: "flex", gap: 8 }}>
          <button className="btn primary" disabled={busy} onClick={() => doCommit(false)}>{amend ? "Amend Commit" : "Commit"}</button>
          <button className="btn" disabled={busy} onClick={() => doCommit(true)}>{amend ? "Amend Commit and Push…" : "Commit and Push…"}</button>
        </div>
      </div>
      </>}
    </div>
  );
}
