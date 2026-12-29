import { useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api, errText } from "../../api/git";
import type { RecentProject } from "../../api/types";
import { Icon } from "../../components/Icon";
import { useStore } from "../../store";
import { useTheme } from "../../theme/theme";
import { askAtOpening } from "../trust/trust";

export async function installCli() {
  const { notify } = useStore.getState();
  try {
    const r = await api.installCli();
    const hint = r.inPath ? "" : `\n\n${r.dir} is not on your PATH yet. Add it to your shell profile:\n  export PATH="${r.dir}:$PATH"`;
    notify("success", "Command-line launcher installed", `Run "git-tools ." in any repository.\nInstalled to ${r.path}${hint}`);
  } catch (e) {
    notify("error", "Cannot install command-line launcher", errText(e));
  }
}

export async function openProject(path?: string) {
  const { notify, setRepo } = useStore.getState();
  let target = path;
  if (!target) {
    const picked = await open({ directory: true, multiple: false, title: "Open Git Repository" });
    if (!picked || Array.isArray(picked)) return;
    target = picked;
  }
  try {
    const top = await api.openRepo(target);
    // one window per repository: if another window already shows it, bring that one forward
    if (await api.focusRepoWindow(top).catch(() => false)) return;
    const trust = await api.trustState(top);
    setRepo(top, trust);
    await askAtOpening(top, trust);
  } catch (e) {
    notify("error", "Cannot open project", errText(e));
  }
}

const initials = (name: string) => name.replace(/[^\p{L}\p{N}]+/gu, " ").trim().split(" ").slice(0, 2).map((w) => w[0]?.toUpperCase() ?? "").join("") || "?";
const COLORS = ["#4a8af4", "#5fb865", "#e0b05c", "#b189f5", "#d5756c", "#3fb6b0", "#e58ac3"];
const colorFor = (s: string) => COLORS[[...s].reduce((a, c) => a + c.charCodeAt(0), 0) % COLORS.length];

export function WelcomeScreen() {
  const [recent, setRecent] = useState<RecentProject[]>([]);
  const [q, setQ] = useState("");
  const showMenu = useStore((s) => s.showMenu);
  const themePref = useTheme((s) => s.pref);
  const setThemePref = useTheme((s) => s.setPref);
  useEffect(() => { api.recentList().then(setRecent).catch(() => {}); }, []);
  const list = recent.filter((p) => !q || p.name.toLowerCase().includes(q.toLowerCase()) || p.path.toLowerCase().includes(q.toLowerCase()));

  return (
    <div style={{ display: "flex", height: "100%" }}>
      <div style={{ width: 240, background: "var(--panel)", borderRight: "1px solid var(--border)", padding: 20, display: "flex", flexDirection: "column", gap: 4 }}>
        <div style={{ display: "flex", alignItems: "center", gap: 10, marginBottom: 20 }}>
          <div style={{ width: 36, height: 36, borderRadius: 8, background: "linear-gradient(135deg,#f97a12,#b345f1 55%,#3574f0)", display: "grid", placeItems: "center" }}>
            <Icon name="branch" size={20} color="#fff" />
          </div>
          <div>
            <div style={{ fontWeight: 600 }}>git-tools</div>
            <div className="muted" style={{ fontSize: 12 }}>0.1.0</div>
          </div>
        </div>
        <div className="row selected focused" style={{ borderRadius: 5 }}>Projects</div>
        <div style={{ flex: 1 }} />
        <label className="muted" style={{ fontSize: 12, marginBottom: 4 }}>Theme</label>
        <select value={themePref} onChange={(e) => setThemePref(e.target.value as "light" | "dark" | "system")} style={{ height: 26, marginBottom: 10 }}>
          <option value="light">Light</option>
          <option value="dark">Dark</option>
          <option value="system">Sync with OS</option>
        </select>
        <button className="btn" onClick={() => installCli()} title="Install the git-tools command so you can run 'git-tools .' from a terminal">
          Install Command-line Launcher…
        </button>
      </div>
      <div style={{ flex: 1, display: "flex", flexDirection: "column", padding: "20px 24px", minWidth: 0 }}>
        <div style={{ display: "flex", gap: 8, marginBottom: 14 }}>
          <div style={{ flex: 1, position: "relative" }}>
            <span style={{ position: "absolute", left: 8, top: 6 }} className="muted"><Icon name="search" /></span>
            <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Search projects" style={{ width: "100%", height: 28, paddingLeft: 30 }} />
          </div>
          <button className="btn primary" onClick={() => openProject()}>Open…</button>
        </div>
        <div style={{ flex: 1, overflow: "auto" }}>
          {list.length === 0 && (
            <div className="muted" style={{ textAlign: "center", marginTop: 80, lineHeight: 1.8 }}>
              {recent.length ? "No matching projects" : <>Welcome to git-tools<br />Open a Git repository to get started.</>}
            </div>
          )}
          {list.map((p) => (
            <div key={p.path} className="row" style={{ height: 52, borderRadius: 6, gap: 12, padding: "0 10px", cursor: "pointer" }}
              onClick={() => openProject(p.path)}
              onContextMenu={(e) => {
                e.preventDefault();
                showMenu(e.clientX, e.clientY, [
                  { label: "Open", onClick: () => openProject(p.path) },
                  { label: "Remove from Recent Projects", onClick: () => api.recentRemove(p.path).then(setRecent) },
                ]);
              }}>
              <div style={{ width: 30, height: 30, borderRadius: 6, background: colorFor(p.name), color: "#fff", display: "grid", placeItems: "center", fontWeight: 600, fontSize: 12 }}>{initials(p.name)}</div>
              <div style={{ minWidth: 0 }}>
                <div className="ellipsis" style={{ fontWeight: 500 }}>{p.name}</div>
                <div className="muted ellipsis" style={{ fontSize: 12 }}>{p.path}</div>
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
