import { useEffect, useMemo, useRef, useState } from "react";
import { errText } from "../../api/git";
import type { TodoAction } from "../../api/irebase";
import { irebaseApi } from "../../api/irebase";
import type { CommitInfo } from "../../api/types";
import { Modal } from "../../components/Dialog";
import { Icon } from "../../components/Icon";
import { useStore } from "../../store";
import { reportOutcome } from "../merge/opActions";
import { ACTIONS, classifyOutcome, initialPlan, isNoop, moveRow, setAction, setMessage, toEntries, validatePlan, type PlanRow } from "./plan";
import { useIrebaseStore } from "./store";

const ACTION_LABEL: Record<TodoAction, string> = { Pick: "pick", Reword: "reword", Edit: "edit", Squash: "squash", Fixup: "fixup", Drop: "drop" };
const ACTION_HINT: Record<TodoAction, string> = {
  Pick: "Use the commit",
  Reword: "Use the commit, but change its message",
  Edit: "Stop at this commit to amend it",
  Squash: "Meld into the previous commit, combining messages",
  Fixup: "Meld into the previous commit, discarding this message",
  Drop: "Remove the commit",
};

async function run(repo: string, from: CommitInfo, rows: PlanRow[]) {
  const s = useStore.getState();
  try {
    const out = await irebaseApi.interactiveRebase(repo, from.hash, toEntries(rows));
    switch (classifyOutcome(out)) {
      case "edit":
        s.notify("info", "Rebase stopped for editing", "Amend the commit, then continue the rebase.");
        break;
      case "execFailed":
        s.notify("warning", "Rebase stopped: rewording failed", out.split(/[\r\n]/).filter((l) => /error|failed|fatal/i.test(l)).join("\n") || undefined);
        break;
      default:
        reportOutcome("Interactive rebase", out, "Interactive rebase finished");
    }
  } catch (e) {
    s.notify("error", "Interactive rebase failed", errText(e));
  } finally {
    s.refresh();
  }
}

export function InteractiveRebaseDialog() {
  const from = useIrebaseStore((s) => s.from);
  const close = useIrebaseStore((s) => s.close);
  const repo = useStore((s) => s.repo);
  const branch = useStore((s) => s.head?.branch ?? null);
  const [commits, setCommits] = useState<CommitInfo[] | null>(null);
  const [rows, setRows] = useState<PlanRow[]>([]);
  const [sel, setSel] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    setCommits(null); setRows([]); setSel(0); setError(null);
    if (!from || !repo) return;
    let live = true;
    irebaseApi.rebaseTodo(repo, from.hash).then((cs) => {
      if (!live) return;
      setCommits(cs);
      setRows(initialPlan(cs));
      setTimeout(() => listRef.current?.focus(), 0);
    }).catch((e) => { if (live) setError(errText(e)); });
    return () => { live = false; };
  }, [from, repo]);

  const problem = useMemo(() => (commits ? validatePlan(rows) : null), [commits, rows]);
  const noop = useMemo(() => !!commits && isNoop(rows, commits), [commits, rows]);

  if (!from || !repo) return null;

  const move = (i: number, delta: number) => {
    const next = moveRow(rows, i, delta);
    if (next === rows) return;
    setRows(next);
    setSel(i + delta);
  };

  const start = () => {
    if (!commits || problem || noop) return;
    const plan = rows;
    close();
    void run(repo, from, plan);
  };

  const onKeyCapture = (e: React.KeyboardEvent) => {
    if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
    const delta = e.key === "ArrowUp" ? -1 : 1;
    if (e.altKey) {
      e.preventDefault();
      e.stopPropagation();
      move(sel, delta);
    } else if (e.target === listRef.current) {
      e.preventDefault();
      setSel((s) => Math.max(0, Math.min(rows.length - 1, s + delta)));
    }
  };

  const title = `Rebasing ${commits ? `${commits.length} commit${commits.length === 1 ? "" : "s"}` : "commits"} from ${from.shortHash}${branch ? ` on ${branch}` : ""}`;

  return (
    <Modal title={title} width={820} onClose={close} footer={<>
      <span className={problem ? "" : "muted"} style={{ marginRight: "auto", alignSelf: "center", fontSize: 12, color: problem ? "var(--warning)" : undefined }}>
        {problem ?? (noop ? "Nothing to change" : "Alt+↑ / Alt+↓ move the selected commit")}
      </span>
      <button className="btn" onClick={close}>Cancel</button>
      <button className="btn primary" disabled={!commits || !!problem || noop} onClick={start}>Start Rebasing</button>
    </>}>
      {error && <div style={{ color: "var(--error)", padding: "8px 0", whiteSpace: "pre-wrap" }}>{error}</div>}
      {!error && !commits && <div className="muted" style={{ padding: "8px 0" }}>Loading commits…</div>}
      {commits && (
        <div ref={listRef} tabIndex={0} className="focus-within-sel" onKeyDownCapture={onKeyCapture}
          style={{ outline: "none", border: "1px solid var(--border)", borderRadius: 4, maxHeight: "60vh", overflow: "auto", minHeight: 80 }}>
          {rows.map((r, i) => {
            const melded = r.action === "Squash" || r.action === "Fixup";
            const dropped = r.action === "Drop";
            return (
              <div key={r.hash} onMouseDown={() => setSel(i)} style={{ borderBottom: i < rows.length - 1 ? "1px solid var(--border)" : undefined }}>
                <div className={"row" + (i === sel ? " selected" : "")} style={{ height: 32, gap: 8 }}>
                  <select value={r.action} title={ACTION_HINT[r.action]} onChange={(e) => setRows((rs) => setAction(rs, i, e.target.value as TodoAction))}
                    onFocus={() => setSel(i)} style={{ width: 92, height: 24, flexShrink: 0 }}>
                    {ACTIONS.map((a) => <option key={a} value={a} title={ACTION_HINT[a]}>{ACTION_LABEL[a]}</option>)}
                  </select>
                  <span className="mono muted" style={{ width: 72, flexShrink: 0, paddingLeft: melded ? 12 : 0 }}>{melded ? "↳ " : ""}{r.shortHash}</span>
                  <span className={"ellipsis" + (dropped ? " muted" : "")} style={{ flex: 1, minWidth: 0, textDecoration: dropped ? "line-through" : undefined }}
                    title={r.subject}>{r.subject}</span>
                  <button className="icon-btn" title="Move Up (Alt+↑)" disabled={i === 0} onClick={() => move(i, -1)}><Icon name="arrowUp" size={14} /></button>
                  <button className="icon-btn" title="Move Down (Alt+↓)" disabled={i === rows.length - 1} onClick={() => move(i, 1)}><Icon name="arrowDown" size={14} /></button>
                </div>
                {r.action === "Reword" && (
                  <div style={{ padding: "2px 8px 8px 114px" }}>
                    <textarea value={r.message} autoFocus onFocus={() => setSel(i)} placeholder="New commit message"
                      onChange={(e) => { const v = e.target.value; setRows((rs) => setMessage(rs, i, v)); }}
                      rows={Math.min(8, Math.max(2, r.message.split("\n").length + 1))}
                      style={{ width: "100%", padding: 6, resize: "vertical", fontFamily: "var(--font-mono)", fontSize: 12 }} />
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}
    </Modal>
  );
}
