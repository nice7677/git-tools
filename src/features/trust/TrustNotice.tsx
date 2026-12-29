import { Icon } from "../../components/Icon";
import { useStore } from "../../store";
import { BLOCKED, CANNOT_SEE, CAN_SEE, found } from "./text";
import { changeTrust } from "./trust";

/** Above the workbench while the folder is not trusted. */
export function TrustBanner() {
  const trust = useStore((s) => s.trust);
  if (!trust || trust.trust === "trusted" || !trust.readable) return null;
  return (
    <div role="status" style={{ display: "flex", alignItems: "center", gap: 8, padding: "5px 10px", fontSize: 12, borderBottom: "1px solid var(--border)", background: "rgba(224,176,92,.15)", flexShrink: 0 }}>
      <Icon name="warning" color="var(--warning)" />
      <span style={{ flex: 1 }}><b>This folder is not trusted.</b> {CAN_SEE} {BLOCKED}</span>
      <button className="btn" onClick={() => changeTrust()}>Trust Folder…</button>
    </div>
  );
}

/** Instead of the workbench when not even the changes can be listed. */
export function TrustNeeded() {
  const trust = useStore((s) => s.trust);
  if (!trust) return null;
  return (
    <div style={{ height: "100%", display: "grid", placeItems: "center", overflow: "auto", background: "var(--bg)" }}>
      <div style={{ maxWidth: 540, padding: 24, lineHeight: 1.6, display: "flex", flexDirection: "column", gap: 10 }}>
        <div style={{ display: "flex", gap: 8, alignItems: "center", fontWeight: 600, fontSize: 15 }}><Icon name="warning" color="var(--warning)" />This folder is not trusted</div>
        <div>{CANNOT_SEE}</div>
        {found(trust).map((t) => <div key={t} style={{ overflowWrap: "anywhere" }}>• {t}</div>)}
        <div>Trust the folder if you made it yourself or know who it is from. Or remove these settings in a terminal: git config --local --edit</div>
        <div style={{ display: "flex", gap: 8 }}>
          <button className="btn primary" onClick={() => changeTrust()}>Trust Folder…</button>
          <button className="btn" onClick={() => useStore.getState().setRepo(null)}>Close Project</button>
        </div>
      </div>
    </div>
  );
}
