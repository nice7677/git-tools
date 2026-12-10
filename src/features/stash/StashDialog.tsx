import { useEffect, useState } from "react";
import { api } from "../../api/git";
import { Modal } from "../../components/Dialog";
import { attempt, useStore } from "../../store";

export function StashDialog() {
  const open = useStore((s) => s.stashOpen);
  const repo = useStore((s) => s.repo);
  const head = useStore((s) => s.head);
  const setOpen = useStore((s) => s.setStashOpen);
  const [message, setMessage] = useState("");
  const [untracked, setUntracked] = useState(false);
  useEffect(() => { if (open) { setMessage(""); setUntracked(false); } }, [open]);
  if (!open || !repo) return null;
  const go = async () => {
    setOpen(false);
    await attempt("Stash failed", () => api.stashSave(repo, message.trim() || null, untracked), "Changes stashed");
  };
  return (
    <Modal title="Stash" width={460} onClose={() => setOpen(false)} footer={<>
      <button className="btn" onClick={() => setOpen(false)}>Cancel</button>
      <button className="btn primary" onClick={go}>Create Stash</button>
    </>}>
      <div className="muted" style={{ marginBottom: 8 }}>Current branch: <b style={{ color: "var(--text)" }}>{head?.branch ?? head?.detachedHash}</b></div>
      <div style={{ marginBottom: 6 }}>Message:</div>
      <input autoFocus value={message} onChange={(e) => setMessage(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") go(); }}
        style={{ width: "100%", height: 28, padding: "0 8px", marginBottom: 12 }} />
      <label style={{ display: "flex", alignItems: "center", gap: 6 }}>
        <input type="checkbox" checked={untracked} onChange={(e) => setUntracked(e.target.checked)} style={{ accentColor: "var(--accent)" }} /> Include untracked files
      </label>
    </Modal>
  );
}
