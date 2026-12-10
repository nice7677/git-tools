import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { api } from "../../api/git";
import type { CommitInfo, GraphRow, LogFilter, LogPage } from "../../api/types";
import { Modal } from "../../components/Dialog";
import { Icon } from "../../components/Icon";
import { Splitter } from "../../components/Splitter";
import { attempt, confirmDialog, promptDialog, useStore } from "../../store";
import { CommitDetails } from "./CommitDetails";
import { formatDate, looksLikeHash } from "./format";
import { GraphCell, graphWidth, ROW_H } from "./GraphCell";
import { RefBadge } from "./RefBadge";
import { cherryPick, revertCommit } from "../branches/actions";
import { ext, extraItems } from "../../extensions";

const PAGE = 200;
type ResetMode = "soft" | "mixed" | "hard" | "keep";

const RESET_MODES: { mode: ResetMode; label: string; desc: string }[] = [
  { mode: "soft", label: "Soft", desc: "Files won't change, differences will be staged for commit." },
  { mode: "mixed", label: "Mixed", desc: "Files won't change, differences won't be staged." },
  { mode: "hard", label: "Hard", desc: "Files will be reverted to the state of the selected commit. Warning: any local changes will be lost." },
  { mode: "keep", label: "Keep", desc: "Files will be reverted to the state of the selected commit, but local changes will be kept intact." },
];

function ResetDialog({ commit, branch, onClose }: { commit: CommitInfo; branch: string; onClose: () => void }) {
  const repo = useStore((s) => s.repo)!;
  const [mode, setMode] = useState<ResetMode>("mixed");
  return (
    <Modal title="Git Reset" onClose={onClose} width={520} footer={<>
      <button className="btn" onClick={onClose}>Cancel</button>
      <button className="btn primary" style={mode === "hard" ? { background: "var(--error)", borderColor: "var(--error)" } : undefined}
        onClick={async () => { onClose(); await attempt("Reset failed", () => api.reset(repo, commit.hash, mode), `Reset ${branch} to ${commit.shortHash}`); }}>Reset</button>
    </>}>
      <div style={{ marginBottom: 12, lineHeight: 1.5 }}>
        This will reset the current branch head to the selected commit,<br />and update the working tree and the index according to the selected mode:
        <div className="muted" style={{ marginTop: 6 }}>{branch} → <span className="mono">{commit.shortHash}</span> "{commit.subject}"</div>
      </div>
      {RESET_MODES.map((m) => (
        <label key={m.mode} style={{ display: "flex", gap: 8, marginBottom: 10, alignItems: "flex-start" }}>
          <input type="radio" name="reset" checked={mode === m.mode} onChange={() => setMode(m.mode)} style={{ marginTop: 3, accentColor: "var(--accent)" }} />
          <span><b>{m.label}</b><br /><span className="muted">{m.desc}</span></span>
        </label>
      ))}
    </Modal>
  );
}

export function LogPanel() {
  const repo = useStore((s) => s.repo)!;
  const version = useStore((s) => s.refsVersion);
  const branches = useStore((s) => s.branches);
  const head = useStore((s) => s.head);
  const op = useStore((s) => s.op);
  const logSelect = useStore((s) => s.logSelect);
  const { showMenu, notify } = useStore.getState();

  const [search, setSearch] = useState("");
  const [textFilter, setTextFilter] = useState("");
  const [branch, setBranch] = useState("");
  const [author, setAuthor] = useState("");
  const [authors, setAuthors] = useState<string[]>([]);
  const [total, setTotal] = useState<number | null>(null);
  const [pagesVer, setPagesVer] = useState(0);
  const [selected, setSelected] = useState<string | null>(null);
  const [detailsW, setDetailsW] = useState(420);
  const [resetFor, setResetFor] = useState<CommitInfo | null>(null);
  const [error, setError] = useState<string | null>(null);

  const pages = useRef(new Map<number, LogPage>());
  const loading = useRef(new Set<number>());
  const loadId = useRef(0);
  const scrollRef = useRef<HTMLDivElement>(null);

  const filter: LogFilter = useMemo(() => ({ text: textFilter || null, branch: branch || null, author: author || null }), [textFilter, branch, author]);

  const ensurePage = useCallback((p: number) => {
    if (pages.current.has(p) || loading.current.has(p)) return;
    const id = loadId.current;
    loading.current.add(p);
    api.logPage(repo, p * PAGE, PAGE).then((pg) => {
      if (id !== loadId.current) return;
      pages.current.set(p, pg);
      loading.current.delete(p);
      setPagesVer((v) => v + 1);
    }).catch(() => loading.current.delete(p));
  }, [repo]);

  // (re)load on repo/filter change immediately, on repository changes with a small debounce
  const firstLoad = useRef(true);
  useEffect(() => {
    const id = ++loadId.current;
    const run = () => {
      api.logLoad(repo, filter).then((t) => {
        if (id !== loadId.current) return;
        pages.current.clear();
        loading.current.clear();
        setError(null);
        setTotal(t);
        setPagesVer((v) => v + 1);
        if (!filter.author && !filter.text) api.authors(repo).then(setAuthors).catch(() => {});
      }).catch((e) => { if (id === loadId.current) { setError(String(e)); setTotal(0); } });
    };
    if (firstLoad.current) { firstLoad.current = false; run(); return; }
    const t = setTimeout(run, 250);
    return () => clearTimeout(t);
  }, [repo, filter, version]);

  // search box: hash jumps to the commit, anything else filters by message
  useEffect(() => {
    const t = setTimeout(async () => {
      const q = search.trim();
      if (looksLikeHash(q)) {
        const idx = await api.logFind(repo, q).catch(() => null);
        if (idx !== null && idx !== undefined) {
          setTextFilter("");
          virt.scrollToIndex(idx, { align: "center" });
          const pg = Math.floor(idx / PAGE);
          ensurePage(pg);
          const p = pages.current.get(pg);
          if (p) setSelected(p.commits[idx % PAGE]?.hash ?? null);
          else setPendingSelect(idx);
          return;
        }
      }
      setTextFilter(q);
    }, 300);
    return () => clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [search]);
  const [pendingSelect, setPendingSelect] = useState<number | null>(null);

  // Annotate → "show this commit in the log"
  useEffect(() => {
    if (!logSelect) return;
    api.logFind(repo, logSelect.hash).then((idx) => {
      if (idx === null || idx === undefined) { notify("info", "Commit not in the current log view", "Clear the log filters and try again."); return; }
      virt.scrollToIndex(idx, { align: "center" });
      ensurePage(Math.floor(idx / PAGE));
      setPendingSelect(idx);
    }).catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [logSelect?.n]);

  const row = (i: number): { c?: CommitInfo; g?: GraphRow } => {
    const p = pages.current.get(Math.floor(i / PAGE));
    if (!p) return {};
    return { c: p.commits[i % PAGE], g: p.graph?.[i % PAGE] };
  };

  useEffect(() => {
    if (pendingSelect === null) return;
    const r = row(pendingSelect);
    if (r.c) { setSelected(r.c.hash); setPendingSelect(null); }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pagesVer, pendingSelect]);

  const virt = useVirtualizer({ count: total ?? 0, getScrollElement: () => scrollRef.current, estimateSize: () => ROW_H, overscan: 30 });
  const items = virt.getVirtualItems();
  useEffect(() => {
    if (!items.length) return;
    const first = Math.floor(items[0].index / PAGE);
    const last = Math.floor(items[items.length - 1].index / PAGE);
    for (let p = first; p <= last; p++) ensurePage(p);
  });

  const gWidth = useMemo(() => {
    const rows: (GraphRow | undefined)[] = [];
    for (const p of pages.current.values()) if (p.graph) rows.push(...p.graph);
    return rows.length ? graphWidth(rows) : 0;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pagesVer]);

  const selectedCommit = useMemo(() => {
    if (!selected) return null;
    for (const p of pages.current.values()) {
      const c = p.commits.find((c) => c.hash === selected);
      if (c) return c;
    }
    return null;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [selected, pagesVer]);

  const headHash = useMemo(() => {
    for (const p of pages.current.values()) {
      const c = p.commits.find((c) => c.refs.some((r) => r.kind === "Head"));
      if (c) return c.hash;
    }
    return null;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pagesVer]);

  const currentBranch = head?.branch ?? null;

  const menu = (e: React.MouseEvent, c: CommitInfo) => {
    e.preventDefault();
    setSelected(c.hash);
    showMenu(e.clientX, e.clientY, [
      { label: "Copy Revision Number", onClick: () => { navigator.clipboard.writeText(c.hash); notify("info", "Revision number copied", c.hash); } },
      { separator: true },
      {
        label: `Checkout Revision '${c.shortHash}'…`, onClick: async () => {
          if (!await confirmDialog("Checkout Revision", `Checkout ${c.shortHash}? HEAD will be detached.`, { okLabel: "Checkout" })) return;
          await attempt("Checkout failed", () => api.checkoutRevision(repo, c.hash), `Checked out ${c.shortHash}`);
        },
      },
      {
        label: "New Branch…", onClick: async () => {
          const r = await promptDialog("Create New Branch", `New branch from ${c.shortHash}:`, "", { okLabel: "Create", checkbox: "Checkout branch", checkedDefault: true });
          if (r) await attempt("Branch creation failed", () => api.createBranch(repo, r.value, c.hash, r.checked), `Branch ${r.value} created`);
        },
      },
      { label: "Reset Current Branch to Here…", disabled: !currentBranch, onClick: () => setResetFor(c) },
      { separator: true },
      { label: "Cherry-Pick", disabled: !!op || c.refs.some((r) => r.kind === "Head"), onClick: () => cherryPick(c.hash, c.subject) },
      { label: "Revert Commit", disabled: !!op, onClick: () => revertCommit(c.hash, c.subject) },
      { separator: true },
      { label: "New Tag…", onClick: () => useStore.getState().setTagDialog({ target: c.hash, label: c.shortHash }) },
      ...extraItems(ext.logCommitMenu, c),
    ]);
  };

  const onKey = (e: React.KeyboardEvent) => {
    if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
    e.preventDefault();
    let idx = -1;
    for (const [p, pg] of pages.current) {
      const i = pg.commits.findIndex((c) => c.hash === selected);
      if (i >= 0) { idx = p * PAGE + i; break; }
    }
    const next = Math.max(0, Math.min((total ?? 1) - 1, idx + (e.key === "ArrowDown" ? 1 : -1)));
    const r = row(next);
    if (r.c) { setSelected(r.c.hash); virt.scrollToIndex(next); }
  };

  const localBranches = branches.filter((b) => !b.isRemote);
  const remoteBranches = branches.filter((b) => b.isRemote);

  return (
    <div style={{ flex: 1, display: "flex", minHeight: 0 }}>
      <div style={{ flex: 1, display: "flex", flexDirection: "column", minWidth: 0 }}>
        <div style={{ height: 36, display: "flex", alignItems: "center", gap: 6, padding: "0 8px", flexShrink: 0 }}>
          <div style={{ position: "relative", width: 260 }}>
            <span style={{ position: "absolute", left: 7, top: 5 }} className="muted"><Icon name="search" size={14} /></span>
            <input value={search} onChange={(e) => setSearch(e.target.value)} placeholder="Text or hash" style={{ width: "100%", height: 26, paddingLeft: 26 }}
              onKeyDown={(e) => { if (e.key === "Escape") setSearch(""); }} />
          </div>
          <select value={branch} onChange={(e) => setBranch(e.target.value)} style={{ height: 26, maxWidth: 200 }} title="Branch">
            <option value="">Branch: All</option>
            {localBranches.length > 0 && <optgroup label="Local">{localBranches.map((b) => <option key={b.name} value={b.name}>{b.name}</option>)}</optgroup>}
            {remoteBranches.length > 0 && <optgroup label="Remote">{remoteBranches.map((b) => <option key={b.name} value={b.name}>{b.name}</option>)}</optgroup>}
          </select>
          <select value={author} onChange={(e) => setAuthor(e.target.value)} style={{ height: 26, maxWidth: 180 }} title="User">
            <option value="">User: All</option>
            {authors.map((a) => <option key={a} value={a}>{a}</option>)}
          </select>
          <button className="icon-btn" title="Refresh" onClick={() => useStore.getState().bump()}><Icon name="refresh" /></button>
          {total !== null && <span className="muted" style={{ marginLeft: "auto", fontSize: 12 }}>{total.toLocaleString()} commits</span>}
        </div>
        <div ref={scrollRef} tabIndex={0} onKeyDown={onKey} className="focus-within-sel" style={{ flex: 1, overflow: "auto", outline: "none", minHeight: 0 }}>
          {error && <div style={{ padding: 12, color: "var(--error)" }}>{error}</div>}
          {total === 0 && !error && <div className="muted" style={{ padding: 24, textAlign: "center" }}>{filter.text || filter.author || filter.branch ? "No commits matching filters" : "No commits yet"}</div>}
          <div style={{ height: virt.getTotalSize(), position: "relative", minWidth: 500 }}>
            {items.map((vi) => {
              const { c, g } = row(vi.index);
              const isSel = !!c && c.hash === selected;
              return (
                <div key={vi.key} className={"row" + (isSel ? " selected" : "")}
                  style={{ position: "absolute", top: 0, left: 0, right: 0, height: ROW_H, transform: `translateY(${vi.start}px)`, padding: "0 8px 0 0", gap: 0 }}
                  onMouseDown={() => c && setSelected(c.hash)} onContextMenu={(e) => c && menu(e, c)}>
                  {!c ? <span className="muted" style={{ paddingLeft: 12 }}>…</span> : <>
                    {g ? <GraphCell row={g} width={gWidth} isHead={c.hash === headHash} /> : <span style={{ width: 12 }} />}
                    <span style={{ flex: 1, display: "flex", alignItems: "center", gap: 8, minWidth: 0, paddingLeft: 4 }}>
                      <span className="ellipsis" style={{ flexShrink: 1, minWidth: 40 }}>{c.subject}</span>
                      {c.refs.length > 0 && <span style={{ display: "flex", gap: 8, marginLeft: "auto", minWidth: 0, overflow: "hidden" }}>{c.refs.map((r) => <RefBadge key={r.kind + r.name} r={r} />)}</span>}
                    </span>
                    <span className="ellipsis muted" style={{ width: 140, paddingLeft: 12, flexShrink: 0 }}>{c.authorName}</span>
                    <span className="muted" style={{ width: 128, paddingLeft: 8, flexShrink: 0, textAlign: "right" }}>{formatDate(c.authorTime)}</span>
                  </>}
                </div>
              );
            })}
          </div>
        </div>
      </div>
      <Splitter dir="x" invert onDrag={(d) => setDetailsW((w) => Math.max(240, Math.min(900, w + d)))} />
      <div style={{ width: detailsW, display: "flex", flexDirection: "column", minHeight: 0 }}>
        <CommitDetails commit={selectedCommit} />
      </div>
      {resetFor && <ResetDialog commit={resetFor} branch={currentBranch ?? "HEAD"} onClose={() => setResetFor(null)} />}
    </div>
  );
}
