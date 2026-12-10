import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { BranchInfo } from "../../api/types";
import { MenuList } from "../../components/ContextMenu";
import { Icon } from "../../components/Icon";
import { MenuItem, useStore } from "../../store";
import { checkoutBranch, deleteBranch, fetchAll, mergeIntoCurrent, newBranch, renameBranch, updateProject } from "./actions";
import { filterBranches } from "./filterBranches";

function itemsFor(b: BranchInfo, current: string | null, close: () => void): MenuItem[] {
  const run = (f: () => void) => () => { close(); f(); };
  const cur = current ?? "HEAD";
  if (b.isCurrent) {
    return [
      { label: `New Branch from '${b.name}'…`, onClick: run(() => newBranch(b.name)) },
      { label: "Update", onClick: run(() => updateProject()) },
      { separator: true },
      { label: "Rename…", onClick: run(() => renameBranch(b)) },
    ];
  }
  const items: MenuItem[] = [
    { label: "Checkout", onClick: run(() => checkoutBranch(b)) },
    { label: `New Branch from '${b.name}'…`, onClick: run(() => newBranch(b.name)) },
    { separator: true },
    { label: `Merge '${b.name}' into '${cur}'`, disabled: !current, onClick: run(() => mergeIntoCurrent(b)) },
  ];
  if (!b.isRemote) {
    items.push({ separator: true }, { label: "Rename…", onClick: run(() => renameBranch(b)) }, { label: "Delete", danger: true, onClick: run(() => deleteBranch(b)) });
  }
  return items;
}

export function BranchesPopup() {
  const pos = useStore((s) => s.branchesOpen);
  const branches = useStore((s) => s.branches);
  const head = useStore((s) => s.head);
  const close = () => useStore.getState().setBranchesOpen(null);
  const [q, setQ] = useState("");
  const [sub, setSub] = useState<{ name: string; x: number; y: number } | null>(null);
  const [collapsed, setCollapsed] = useState<{ local: boolean; remote: boolean }>({ local: false, remote: false });
  const [active, setActive] = useState(0);
  const ref = useRef<HTMLDivElement>(null);
  const [adj, setAdj] = useState<{ x: number; y: number } | null>(null);

  useEffect(() => { if (pos) { setQ(""); setSub(null); setActive(0); useStore.getState().refresh(); } }, [pos]);
  useLayoutEffect(() => {
    if (!pos || !ref.current) return;
    const r = ref.current.getBoundingClientRect();
    setAdj({ x: Math.max(4, Math.min(pos.x, window.innerWidth - r.width - 4)), y: Math.max(4, Math.min(pos.y, window.innerHeight - r.height - 4)) });
  }, [pos]);
  useEffect(() => {
    if (!pos) return;
    const down = () => close();
    window.addEventListener("mousedown", down);
    return () => window.removeEventListener("mousedown", down);
  }, [pos]);
  if (!pos) return null;

  const { local, remote } = filterBranches(branches, q);
  const flat = [...(collapsed.local ? [] : local), ...(collapsed.remote ? [] : remote)];
  const current = head?.branch ?? null;

  const openSub = (b: BranchInfo, el: HTMLElement) => {
    const r = el.getBoundingClientRect();
    setSub({ name: b.name + (b.isRemote ? "@r" : ""), x: r.right + 2, y: r.top - 5 });
  };

  const section = (title: string, key: "local" | "remote", list: BranchInfo[]) => list.length === 0 ? null : (
    <>
      <div className="row" style={{ fontWeight: 600, fontSize: 12, color: "var(--text-muted)", paddingLeft: 10, cursor: "pointer" }}
        onClick={() => setCollapsed((c) => ({ ...c, [key]: !c[key] }))}>
        <Icon name={collapsed[key] ? "chevronRight" : "chevronDown"} size={12} /> {title}
      </div>
      {!collapsed[key] && list.map((b) => {
        const idx = flat.indexOf(b);
        const id = b.name + (b.isRemote ? "@r" : "");
        const hi = idx === active || sub?.name === id;
        return (
          <div key={id} className="row" style={{ margin: "0 5px", borderRadius: 4, paddingLeft: 18, background: hi ? "var(--selection)" : undefined }}
            onMouseEnter={(e) => { setActive(idx); openSub(b, e.currentTarget); }}
            onClick={(e) => openSub(b, e.currentTarget)}>
            <Icon name={b.isCurrent ? "tag" : "branch"} size={14} color={b.isCurrent ? "var(--ref-head)" : "var(--text-muted)"} />
            <span className="ellipsis" style={{ flex: 1 }}>{b.name}</span>
            {(b.ahead > 0 || b.behind > 0) && (
              <span style={{ fontSize: 11, display: "flex", gap: 4 }}>
                {b.behind > 0 && <span style={{ color: "var(--modified)" }}>↓{b.behind}</span>}
                {b.ahead > 0 && <span style={{ color: "var(--added)" }}>↑{b.ahead}</span>}
              </span>
            )}
            <Icon name="chevronRight" size={14} color="var(--text-muted)" />
          </div>
        );
      })}
    </>
  );

  const subBranch = sub ? flat.find((b) => b.name + (b.isRemote ? "@r" : "") === sub.name) : null;

  return (
    <div ref={ref} onMouseDown={(e) => e.stopPropagation()} style={{
      position: "fixed", left: adj?.x ?? pos.x, top: adj?.y ?? pos.y, width: 340, maxHeight: "70vh", display: "flex", flexDirection: "column",
      background: "var(--panel)", border: "1px solid var(--border-strong)", borderRadius: 8, boxShadow: "0 8px 24px rgba(0,0,0,.45)", zIndex: 950, paddingBottom: 6,
    }}
      onKeyDown={(e) => {
        if (e.key === "Escape") { e.stopPropagation(); close(); }
        else if (e.key === "ArrowDown") { e.preventDefault(); setActive((a) => Math.min(flat.length - 1, a + 1)); setSub(null); }
        else if (e.key === "ArrowUp") { e.preventDefault(); setActive((a) => Math.max(0, a - 1)); setSub(null); }
        else if (e.key === "Enter" && flat[active]) { e.preventDefault(); const b = flat[active]; close(); if (!b.isCurrent) checkoutBranch(b); }
      }}>
      <div style={{ padding: 8, display: "flex", gap: 6 }}>
        <input autoFocus value={q} onChange={(e) => { setQ(e.target.value); setActive(0); setSub(null); }} placeholder="Search branches" style={{ flex: 1, height: 26, padding: "0 8px" }} />
        <button className="icon-btn" title="Fetch" onClick={() => { close(); fetchAll(); }}><Icon name="fetch" /></button>
      </div>
      <div style={{ overflow: "auto" }}>
        {!q && <>
          <div className="row" style={{ margin: "0 5px", borderRadius: 4 }} onMouseEnter={() => setSub(null)} onClick={() => { close(); newBranch(null); }}>
            <Icon name="plus" size={14} /> New Branch…
          </div>
          <div style={{ height: 1, background: "var(--border)", margin: "4px 0" }} />
        </>}
        {section("Local", "local", local)}
        {section("Remote", "remote", remote)}
        {local.length === 0 && remote.length === 0 && <div className="muted" style={{ padding: "6px 14px" }}>{branches.length ? "No matching branches" : "No branches yet"}</div>}
      </div>
      {sub && subBranch && <MenuList items={itemsFor(subBranch, current, close)} x={sub.x} y={sub.y} onClose={() => setSub(null)} />}
    </div>
  );
}
