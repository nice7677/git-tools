import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { Workbench } from "./components/Workbench";
import { ToolStripe } from "./components/ToolStripe";
import { ContextMenu } from "./components/ContextMenu";
import { DialogHost } from "./components/Dialog";
import { CommitPanel } from "./features/commit/CommitPanel";
import { DiffTabs } from "./features/diff/DiffTabs";
import { GitToolWindow } from "./features/log/GitToolWindow";
import { WelcomeScreen } from "./features/welcome/WelcomeScreen";
import { useStore } from "./store";

function useBackendEvents() {
  useEffect(() => {
    const subs = [
      listen<{ repo: string }>("repo-changed", (e) => {
        const s = useStore.getState();
        if (e.payload.repo === s.repo) { s.refresh(); s.bump(); }
      }),
      listen<{ repo: string; line: string; isError: boolean }>("git-console", (e) => {
        const s = useStore.getState();
        if (e.payload.repo === s.repo) s.log(e.payload.line, e.payload.isError);
      }),
      listen<{ repo: string; op: string; running: boolean }>("git-op", (e) => useStore.getState().setOp(e.payload.op, e.payload.running)),
    ];
    return () => { subs.forEach((p) => p.then((un) => un())); };
  }, []);
}

export default function App() {
  useBackendEvents();
  const repo = useStore((s) => s.repo);
  const leftTool = useStore((s) => s.leftTool);
  const bottomTool = useStore((s) => s.bottomTool);
  const { setLeftTool, setBottomTool } = useStore.getState();

  return (
    <>
      {!repo ? <WelcomeScreen /> : (
        <Workbench
          toolbar={<div style={{ height: 40, background: "var(--panel)", borderBottom: "1px solid var(--border)" }} />}
          stripe={<ToolStripe
            top={[{ id: "commit", icon: "commit", title: "Commit", active: leftTool === "commit", onClick: () => setLeftTool(leftTool ? null : "commit") }]}
            bottom={[{ id: "git", icon: "branch", title: "Git", active: bottomTool === "git", onClick: () => setBottomTool(bottomTool ? null : "git") }]} />}
          left={leftTool === "commit" ? <CommitPanel /> : null}
          main={<DiffTabs />}
          bottom={bottomTool ? <GitToolWindow /> : null}
          status={<div style={{ height: 24, background: "var(--panel)", borderTop: "1px solid var(--border)" }} />}
        />
      )}
      <ContextMenu />
      <DialogHost />
    </>
  );
}
