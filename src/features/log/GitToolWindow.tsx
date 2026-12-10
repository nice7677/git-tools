import { Icon } from "../../components/Icon";
import { useStore } from "../../store";
import { ConsolePanel } from "../console/ConsolePanel";
import { LogPanel } from "./LogPanel";

export function GitToolWindow() {
  const tab = useStore((s) => s.bottomTab);
  const setBottomTool = useStore((s) => s.setBottomTool);
  const errors = useStore((s) => s.consoleLines.some((l) => l.isError));
  return (
    <div style={{ flex: 1, display: "flex", flexDirection: "column", minHeight: 0 }}>
      <div style={{ height: 32, display: "flex", alignItems: "center", padding: "0 6px 0 12px", gap: 12, flexShrink: 0, borderBottom: "1px solid var(--border)" }}>
        <b>Git</b>
        <div className="tabs">
          <div className={"tab" + (tab === "log" ? " active" : "")} onClick={() => setBottomTool("git", "log")}>Log</div>
          <div className={"tab" + (tab === "console" ? " active" : "")} onClick={() => setBottomTool("git", "console")}>
            Console{errors && <span style={{ width: 6, height: 6, borderRadius: 3, background: "var(--error)", marginLeft: 6 }} />}
          </div>
        </div>
        <span style={{ flex: 1 }} />
        <button className="icon-btn" title="Hide" onClick={() => setBottomTool(null)}><Icon name="close" size={14} /></button>
      </div>
      {tab === "log" ? <LogPanel /> : <ConsolePanel />}
    </div>
  );
}
