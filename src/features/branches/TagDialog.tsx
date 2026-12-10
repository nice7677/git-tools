import { useEffect, useState } from "react";
import { api } from "../../api/git";
import { Modal } from "../../components/Dialog";
import { attempt, useStore } from "../../store";

export function TagDialog() {
  const d = useStore((s) => s.tagDialog);
  const repo = useStore((s) => s.repo);
  const setD = useStore((s) => s.setTagDialog);
  const [name, setName] = useState("");
  const [message, setMessage] = useState("");
  useEffect(() => { if (d) { setName(""); setMessage(""); } }, [d]);
  if (!d || !repo) return null;
  const ok = name.trim().length > 0;
  const create = async () => {
    if (!ok) return;
    setD(null);
    await attempt("Tag creation failed", () => api.createTag(repo, name.trim(), d.target, message.trim() || null), `Tag ${name.trim()} created`);
  };
  return (
    <Modal title={`Tag ${d.label}`} width={460} onClose={() => setD(null)} footer={<>
      <button className="btn" onClick={() => setD(null)}>Cancel</button>
      <button className="btn primary" disabled={!ok} onClick={create}>Create Tag</button>
    </>}>
      <div style={{ marginBottom: 6 }}>Tag name:</div>
      <input autoFocus value={name} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => { if (e.key === "Enter") create(); }}
        style={{ width: "100%", height: 28, padding: "0 8px", marginBottom: 12 }} />
      <div style={{ marginBottom: 6 }}>Message <span className="muted">(optional — creates an annotated tag)</span>:</div>
      <textarea value={message} onChange={(e) => setMessage(e.target.value)} style={{ width: "100%", height: 80, padding: 8, resize: "none" }} />
    </Modal>
  );
}
