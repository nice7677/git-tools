import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { Workbench } from "./components/Workbench";
import { ToolStripe } from "./components/ToolStripe";
import { ContextMenu } from "./components/ContextMenu";
import { DialogHost } from "./components/Dialog";
import { StatusBar, Toolbar } from "./components/Toolbar";
import { BranchesPopup } from "./features/branches/BranchesPopup";
import { CommitPanel } from "./features/commit/CommitPanel";
import { DiffTabs } from "./features/diff/DiffTabs";
import { GitToolWindow } from "./features/log/GitToolWindow";
import { Notifications } from "./features/notify/Notifications";
import { PushDialog } from "./features/push/PushDialog";
import { openProject, WelcomeScreen } from "./features/welcome/WelcomeScreen";
import { api } from "./api/git";
import { useShortcuts } from "./shortcuts";
import { isMac, useStore } from "./store";

function useBackendEvents() {
  useEffect(() => {
    const subs = [
      listen<{ repo: string; refs: boolean }>("repo-changed", (e) => {
        const s = useStore.getState();
        if (e.payload.repo === s.repo) { s.refresh(); s.bump(e.payload.refs); }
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
  useShortcuts();
  useEffect(() => { api.initialRepo().then((p) => { if (p) openProject(p); }).catch(() => {}); }, []);
  const repo = useStore((s) => s.repo);
  const leftTool = useStore((s) => s.leftTool);
  const bottomTool = useStore((s) => s.bottomTool);
  const { setLeftTool, setBottomTool } = useStore.getState();
  const alt = isMac ? "⌘" : "Alt+";

  return (
    <>
      {!repo ? <WelcomeScreen /> : (
        <Workbench
          key={repo}
          toolbar={<Toolbar />}
          stripe={<ToolStripe
            top={[{ id: "commit", icon: "commit", title: `Commit (${alt}0)`, active: leftTool === "commit", onClick: () => setLeftTool(leftTool ? null : "commit") }]}
            bottom={[{ id: "git", icon: "branch", title: `Git (${alt}9)`, active: bottomTool === "git", onClick: () => setBottomTool(bottomTool ? null : "git") }]} />}
          left={leftTool === "commit" ? <CommitPanel /> : null}
          main={<DiffTabs />}
          bottom={bottomTool ? <GitToolWindow /> : null}
          status={<StatusBar />}
        />
      )}
      {repo && <BranchesPopup />}
      {repo && <PushDialog />}
      <ContextMenu />
      <DialogHost />
      <Notifications />
    </>
  );
}
