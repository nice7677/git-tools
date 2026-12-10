import { useEffect, useState } from "react";
import { api } from "../../api/git";
import { Modal } from "../../components/Dialog";
import { attempt, useStore } from "../../store";

const KEY = "git-tools.update";
type Saved = { rebase: boolean; skipDialog: boolean };

export function loadUpdatePrefs(): Saved {
  try { return { rebase: false, skipDialog: false, ...JSON.parse(localStorage.getItem(KEY) ?? "{}") }; } catch { return { rebase: false, skipDialog: false }; }
}
function savePrefs(p: Saved) { try { localStorage.setItem(KEY, JSON.stringify(p)); } catch { /* ignore */ } }

export async function runUpdate(rebase: boolean) {
  const { repo } = useStore.getState();
  if (!repo) return;
  await attempt("Update failed", () => api.pull(repo, rebase));
  const op = await api.operationState(repo).catch(() => null);
  const s = useStore.getState();
  if (op) { s.notify("warning", "Update stopped on conflicts", "Resolve the conflicts, then continue."); s.setConflictsOpen(true); }
  else s.notify("success", "Project updated");
}

export function UpdateDialog() {
  const open = useStore((s) => s.updateOpen);
  const head = useStore((s) => s.head);
  const setOpen = useStore((s) => s.setUpdateOpen);
  const [rebase, setRebase] = useState(false);
  const [skip, setSkip] = useState(false);
  useEffect(() => { if (open) { const p = loadUpdatePrefs(); setRebase(p.rebase); setSkip(false); } }, [open]);
  if (!open) return null;
  const go = () => { savePrefs({ rebase, skipDialog: skip }); setOpen(false); runUpdate(rebase); };
  return (
    <Modal title="Update Project" width={460} onClose={() => setOpen(false)} footer={<>
      <button className="btn" onClick={() => setOpen(false)}>Cancel</button>
      <button className="btn primary" autoFocus onClick={go}>OK</button>
    </>}>
      <div className="muted" style={{ marginBottom: 10 }}>Update <b style={{ color: "var(--text)" }}>{head?.branch}</b> from <b style={{ color: "var(--text)" }}>{head?.upstream}</b></div>
      <div style={{ fontWeight: 600, marginBottom: 6 }}>Update type</div>
      <label style={{ display: "flex", gap: 8, marginBottom: 6 }}><input type="radio" checked={!rebase} onChange={() => setRebase(false)} style={{ accentColor: "var(--accent)" }} />Merge incoming changes into the current branch</label>
      <label style={{ display: "flex", gap: 8, marginBottom: 12 }}><input type="radio" checked={rebase} onChange={() => setRebase(true)} style={{ accentColor: "var(--accent)" }} />Rebase the current branch on top of incoming changes</label>
      <label style={{ display: "flex", gap: 8 }}><input type="checkbox" checked={skip} onChange={(e) => setSkip(e.target.checked)} style={{ accentColor: "var(--accent)" }} />Don't show again</label>
    </Modal>
  );
}
