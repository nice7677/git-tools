import { useState } from "react";
import { Workbench } from "./components/Workbench";
import { ToolStripe } from "./components/ToolStripe";
import { Icon } from "./components/Icon";

export default function App() {
  const [leftOpen, setLeftOpen] = useState(true);
  const [bottomOpen, setBottomOpen] = useState(true);
  return (
    <Workbench
      toolbar={<div style={{ height: 40, background: "var(--panel)", borderBottom: "1px solid var(--border)", display: "flex", alignItems: "center", padding: "0 8px", gap: 8 }}>
        <b>git-diff-tools</b><span className="muted">⎇ main</span>
      </div>}
      stripe={<ToolStripe
        top={[{ id: "commit", icon: "commit", title: "Commit", active: leftOpen, onClick: () => setLeftOpen(!leftOpen) }]}
        bottom={[{ id: "git", icon: "branch", title: "Git", active: bottomOpen, onClick: () => setBottomOpen(!bottomOpen) }]} />}
      left={leftOpen ? <div className="panel-header">Commit</div> : null}
      main={<div style={{ flex: 1, display: "grid", placeItems: "center" }} className="muted"><Icon name="git" size={48} /></div>}
      bottom={bottomOpen ? <div className="panel-header">Git</div> : null}
      status={<div style={{ height: 24, background: "var(--panel)", borderTop: "1px solid var(--border)" }} />}
    />
  );
}
