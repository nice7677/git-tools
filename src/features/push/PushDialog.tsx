import { useEffect, useState } from "react";
import { api, errText } from "../../api/git";
import type { CommitInfo } from "../../api/types";
import { Modal } from "../../components/Dialog";
import { attempt, confirmDialog, useStore } from "../../store";
import { formatDate } from "../log/format";

export function PushDialog() {
  const open = useStore((s) => s.pushOpen);
  const repo = useStore((s) => s.repo);
  const head = useStore((s) => s.head);
  const setOpen = useStore((s) => s.setPushOpen);
  const [commits, setCommits] = useState<CommitInfo[] | null>(null);
  const [remotes, setRemotes] = useState<string[]>([]);
  const [remote, setRemote] = useState("");
  const [force, setForce] = useState(false);
  const [pushTags, setPushTags] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const upstream = head?.upstream ?? null;
  const upstreamRemote = upstream ? upstream.slice(0, upstream.indexOf("/")) : null;
  const branch = head?.branch ?? null;

  useEffect(() => {
    if (!open || !repo) return;
    setCommits(null); setErr(null); setForce(false); setPushTags(false);
    Promise.all([api.outgoing(repo), api.remotes(repo)]).then(([c, r]) => {
      setCommits(c);
      setRemotes(r);
      setRemote(upstreamRemote && r.includes(upstreamRemote) ? upstreamRemote : r.includes("origin") ? "origin" : r[0] ?? "");
    }).catch((e) => setErr(errText(e)));
  }, [open, repo]);

  if (!open || !repo) return null;
  const close = () => setOpen(false);

  const doPush = async () => {
    if (!branch || !remote) return;
    if (force && !await confirmDialog("Force Push", `Force push '${branch}' to '${remote}'?\nRemote commits not in your branch will be overwritten (uses --force-with-lease).`, { okLabel: "Force Push", danger: true })) return;
    setBusy(true);
    close();
    const setUpstream = !upstream;
    await attempt("Push failed", () => api.push(repo, branch, remote, setUpstream, force, pushTags), `Pushed ${commits?.length ?? 0} commit${commits?.length === 1 ? "" : "s"} to ${remote}/${branch}`);
    setBusy(false);
  };

  let body: React.ReactNode;
  if (!branch) body = <div className="muted">HEAD is detached. Checkout a branch to push.</div>;
  else if (err) body = <div style={{ color: "var(--error)" }}>{err}</div>;
  else if (!commits) body = <div className="muted">Loading…</div>;
  else if (!remotes.length) body = <div className="muted">No remotes are configured for this repository.</div>;
  else body = (
    <>
      <div style={{ display: "flex", alignItems: "center", gap: 6, marginBottom: 10 }}>
        <b>{branch}</b><span className="muted">→</span>
        {remotes.length > 1 ? (
          <select value={remote} onChange={(e) => setRemote(e.target.value)} style={{ height: 24 }}>{remotes.map((r) => <option key={r}>{r}</option>)}</select>
        ) : <span>{remote}</span>}
        <span className="muted">:</span><b>{branch}</b>
        {!upstream && <span style={{ marginLeft: 6, fontSize: 11, color: "var(--added)", border: "1px solid var(--added)", borderRadius: 3, padding: "0 4px" }}>New</span>}
      </div>
      <div style={{ border: "1px solid var(--border)", borderRadius: 6, maxHeight: 320, overflow: "auto", background: "var(--bg)" }}>
        {commits.length === 0 && <div className="muted" style={{ padding: 12 }}>No commits to push{upstream ? "" : " — the branch will be published"}.</div>}
        {commits.map((c) => (
          <div key={c.hash} className="row" style={{ gap: 10 }}>
            <span className="ellipsis" style={{ flex: 1 }}>{c.subject}</span>
            <span className="muted ellipsis" style={{ width: 110 }}>{c.authorName}</span>
            <span className="muted" style={{ width: 110, textAlign: "right" }}>{formatDate(c.authorTime)}</span>
          </div>
        ))}
      </div>
      <label style={{ display: "flex", alignItems: "center", gap: 6, marginTop: 12 }}>
        <input type="checkbox" checked={force} onChange={(e) => setForce(e.target.checked)} style={{ accentColor: "var(--accent)" }} /> Force push
      </label>
      <label style={{ display: "flex", alignItems: "center", gap: 6, marginTop: 6 }}>
        <input type="checkbox" checked={pushTags} onChange={(e) => setPushTags(e.target.checked)} style={{ accentColor: "var(--accent)" }} /> Push tags
      </label>
    </>
  );

  const canPush = !!branch && !!remote && !!commits && !err && (commits.length > 0 || !upstream || force || pushTags);
  return (
    <Modal title={`Push Commits to ${repo.slice(repo.replace(/\\/g, "/").lastIndexOf("/") + 1)}`} onClose={close} width={620} footer={<>
      <button className="btn" onClick={close}>Cancel</button>
      <button className="btn primary" disabled={!canPush || busy} onClick={doPush}
        style={force ? { background: "var(--error)", borderColor: "var(--error)" } : undefined}>{force ? "Force Push" : "Push"}</button>
    </>}>
      {body}
    </Modal>
  );
}
