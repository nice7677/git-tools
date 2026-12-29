import { useEffect, useState } from "react";
import { api } from "../api/git";
import type { RecentProject } from "../api/types";
import { fetchAll, updateProject } from "../features/branches/actions";
import { installCli, openProject } from "../features/welcome/WelcomeScreen";
import { changeTrust } from "../features/trust/trust";
import { isMac, modKey, useStore } from "../store";
import { Icon } from "./Icon";
import { useTheme } from "../theme/theme";

export function branchLabel(head: { branch: string | null; detachedHash: string | null } | null) {
  if (!head) return "…";
  return head.branch ?? (head.detachedHash ? head.detachedHash : "HEAD");
}

export function Toolbar() {
  const repo = useStore((s) => s.repo)!;
  const head = useStore((s) => s.head);
  const ops = useStore((s) => s.ops);
  const trust = useStore((s) => s.trust);
  const { setBranchesOpen, setPushOpen, focusCommit, showMenu, setRepo } = useStore.getState();
  const [recent, setRecent] = useState<RecentProject[]>([]);
  useEffect(() => { api.recentList().then(setRecent).catch(() => {}); }, [repo]);
  const name = repo.replace(/\\/g, "/").split("/").pop();

  const projectMenu = (e: React.MouseEvent) => {
    const r = e.currentTarget.getBoundingClientRect();
    showMenu(r.left, r.bottom + 4, [
      { label: "Open…", onClick: () => openProject() },
      { label: "Recent Projects", submenu: recent.filter((p) => p.path !== repo).slice(0, 15).map((p) => ({ label: `${p.name}  —  ${p.path}`, onClick: () => openProject(p.path) })) },
      { separator: true },
      { label: trust?.trust === "trusted" ? "Stop Trusting This Folder" : "Trust This Folder…", onClick: () => changeTrust() },
      { separator: true },
      { label: "Install Command-line Launcher…", onClick: () => installCli() },
      {
        label: "Theme", submenu: (["light", "dark", "system"] as const).map((t) => ({
          label: `${useTheme.getState().pref === t ? "✓ " : "\u2003"}${t === "light" ? "Light" : t === "dark" ? "Dark" : "Sync with OS"}`,
          onClick: () => useTheme.getState().setPref(t),
        })),
      },
      { separator: true },
      { label: "Close Project", onClick: () => setRepo(null) },
    ]);
  };

  const busy = Object.values(ops).some(Boolean);
  const pushShortcut = isMac ? "⇧⌘K" : "Ctrl+Shift+K";
  return (
    <div data-tauri-drag-region style={{ height: 40, background: "var(--panel)", borderBottom: "1px solid var(--border)", display: "flex", alignItems: "center", padding: "0 8px", gap: 4, flexShrink: 0 }}>
      <button className="icon-btn" onClick={projectMenu} style={{ fontWeight: 600, gap: 8 }} title={repo}>
        <span style={{ width: 22, height: 22, borderRadius: 5, background: "#4a8af4", color: "#fff", display: "grid", placeItems: "center", fontSize: 11 }}>
          {(name ?? "?").slice(0, 2).toUpperCase()}
        </span>
        {name}
        <Icon name="chevronDown" size={14} color="var(--text-muted)" />
      </button>
      <button className="icon-btn" title="Git Branches" onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setBranchesOpen({ x: r.left, y: r.bottom + 4 }); }} style={{ gap: 6 }}>
        <Icon name="branch" />
        <span>{branchLabel(head)}</span>
        <Icon name="chevronDown" size={14} color="var(--text-muted)" />
      </button>
      <div data-tauri-drag-region style={{ flex: 1, alignSelf: "stretch" }} />
      {busy && <span className="muted" style={{ fontSize: 12, marginRight: 8 }}>{ops.push ? "Pushing…" : ops.pull ? "Updating…" : ops.fetch ? "Fetching…" : "Working…"}</span>}
      <button className="icon-btn" title={`Update Project… (${modKey}T)`} disabled={!!ops.pull} onClick={() => updateProject()}><Icon name="update" color="var(--icon-blue)" /></button>
      <button className="icon-btn" title={`Commit… (${modKey}K)`} onClick={() => focusCommit()}><Icon name="commit" color="var(--icon-green)" /></button>
      <button className="icon-btn" title={`Push… (${pushShortcut})`} disabled={!!ops.push} onClick={() => setPushOpen(true)}><Icon name="push" color="var(--icon-green)" /></button>
      <button className="icon-btn" title="Fetch" disabled={!!ops.fetch} onClick={() => fetchAll()}><Icon name="fetch" /></button>
    </div>
  );
}

export function StatusBar() {
  const repo = useStore((s) => s.repo)!;
  const head = useStore((s) => s.head);
  const ops = useStore((s) => s.ops);
  const changes = useStore((s) => s.changes);
  const setBranchesOpen = useStore((s) => s.setBranchesOpen);
  const running = Object.entries(ops).filter(([, v]) => v).map(([k]) => k);
  return (
    <div style={{ height: 24, background: "var(--panel)", borderTop: "1px solid var(--border)", display: "flex", alignItems: "center", padding: "0 10px", gap: 14, fontSize: 12, flexShrink: 0 }} className="muted">
      <span className="ellipsis">{repo}</span>
      {running.length > 0 && <span style={{ display: "flex", alignItems: "center", gap: 6 }}><span className="spinner" />{running.map((r) => r[0].toUpperCase() + r.slice(1)).join(", ")}…</span>}
      <span style={{ flex: 1 }} />
      <span>{changes.length} change{changes.length === 1 ? "" : "s"}</span>
      <span style={{ display: "flex", alignItems: "center", gap: 4, cursor: "pointer" }}
        onClick={(e) => { const r = e.currentTarget.getBoundingClientRect(); setBranchesOpen({ x: r.right - 340, y: r.top - 8 - 400 }); }}>
        <Icon name="branch" size={13} />{branchLabel(head)}
        {head && head.behind > 0 && <span style={{ color: "var(--modified)" }}>↓{head.behind}</span>}
        {head && head.ahead > 0 && <span style={{ color: "var(--added)" }}>↑{head.ahead}</span>}
      </span>
    </div>
  );
}
