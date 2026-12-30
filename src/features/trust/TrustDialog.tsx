import { Modal } from "../../components/Dialog";
import { useStore } from "../../store";
import { BLOCKED, CANNOT_SEE, CAN_SEE, found } from "./text";

export function TrustDialog() {
  const ask = useStore((s) => s.trustAsk);
  if (!ask) return null;
  const { info, repo, forAction, resolve } = ask;
  const things = found(info);
  return (
    <Modal question title="Do you trust this folder?" width={540} onClose={() => resolve("later")} footer={<>
      {/* Enter must never trust */}
      {forAction
        ? <button className="btn" autoFocus onClick={() => resolve("later")}>Cancel</button>
        : <button className="btn" autoFocus onClick={() => resolve("viewOnly")}>{info.readable ? "Don’t Trust, Only Look" : "Don’t Trust"}</button>}
      <button className="btn primary" onClick={() => resolve("trust")}>{forAction ? "Trust Folder and Continue" : "Trust Folder"}</button>
    </>}>
      <div style={{ lineHeight: 1.5, display: "flex", flexDirection: "column", gap: 10 }}>
        <code style={{ overflowWrap: "anywhere" }}>{repo}</code>
        <div>A folder from someone else can bring programs along. Git starts them by itself, for example when you commit. They can do anything on this computer that you can do.</div>
        {things.length > 0
          ? <div style={{ padding: "8px 10px", borderRadius: 6, border: "1px solid var(--warning)" }}>
              <b>Found in this folder</b>
              {things.map((t) => <div key={t} style={{ overflowWrap: "anywhere" }}>• {t}</div>)}
            </div>
          : <div>Nothing of that kind was found in this folder now.</div>}
        <div><b>If you trust it</b>, everything works as usual, also in its submodules.</div>
        <div><b>If you don’t</b>, nothing the folder brought along is started.<br />{info.readable ? CAN_SEE : CANNOT_SEE}<br />{BLOCKED}</div>
        <div className="muted" style={{ fontSize: 12 }}>
          Trust only what you made yourself or got from people you know. Your answer is remembered for this folder, and you can change it in the project menu. Folders you used before this version are asked about once, too.
        </div>
      </div>
    </Modal>
  );
}
