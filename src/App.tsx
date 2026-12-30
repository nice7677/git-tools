import { useEffect } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Workbench } from "./components/Workbench";
import { ToolStripe } from "./components/ToolStripe";
import { ContextMenu } from "./components/ContextMenu";
import { watchLayers } from "./components/layers";
import { DialogHost } from "./components/Dialog";
import { StatusBar, Toolbar } from "./components/Toolbar";
import { BranchesPopup } from "./features/branches/BranchesPopup";
import { CommitPanel } from "./features/commit/CommitPanel";
import { DiffTabs } from "./features/diff/DiffTabs";
import { GitToolWindow } from "./features/log/GitToolWindow";
import { Notifications } from "./features/notify/Notifications";
import { PushDialog } from "./features/push/PushDialog";
import { ConflictsDialog } from "./features/merge/ConflictsDialog";
import { MergeWindow } from "./features/merge/MergeWindow";
import { UpdateDialog } from "./features/branches/UpdateDialog";
import { TagDialog } from "./features/branches/TagDialog";
import { StashDialog } from "./features/stash/StashDialog";
import { TrustDialog } from "./features/trust/TrustDialog";
import { TrustBanner, TrustNeeded } from "./features/trust/TrustNotice";
import { openProject, WelcomeScreen } from "./features/welcome/WelcomeScreen";
import { api } from "./api/git";
import { useShortcuts } from "./shortcuts";
import { ErrorBoundary } from "./components/ErrorBoundary";
import { ext } from "./extensions";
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
      listen<{ repo: string; op: string; running: boolean }>("git-op", (e) => {
        const s = useStore.getState();
        if (e.payload.repo === s.repo) s.setOp(e.payload.op, e.payload.running);
      }),
      listen<{ label: string; repo: string }>("open-repo", (e) => {
        if (e.payload.label === getCurrentWindow().label) openProject(e.payload.repo);
      }),
      listen<{ label: string; message: string }>("cli-error", (e) => {
        if (e.payload.label === getCurrentWindow().label) useStore.getState().notify("error", "Cannot open project", e.payload.message);
      }),
    ];
    return () => { subs.forEach((p) => p.then((un) => un())); };
  }, []);
}

export default function App() {
  useBackendEvents();
  useShortcuts();
  useEffect(() => watchLayers(), []);
  useEffect(() => {
    // windows opened for a repository carry it in the URL; the first window gets it from the command line
    const fromUrl = new URLSearchParams(window.location.search).get("repo");
    if (fromUrl) openProject(fromUrl);
    else api.initialRepo().then((p) => { if (p) openProject(p); }).catch(() => {});
  }, []);
  const repo = useStore((s) => s.repo);
  const readable = useStore((s) => s.trust?.readable ?? true);
  const leftTool = useStore((s) => s.leftTool);
  const bottomTool = useStore((s) => s.bottomTool);
  const { setLeftTool, setBottomTool } = useStore.getState();
  const alt = isMac ? "⌘" : "Alt+";

  return (
    <>
      {!repo ? <WelcomeScreen /> : !readable ? <TrustNeeded /> : (
        <Workbench
          key={repo}
          toolbar={<><Toolbar /><TrustBanner /></>}
          stripe={<ToolStripe
            top={[{ id: "commit", icon: "commit", title: `Commit (${alt}0)`, active: leftTool === "commit", onClick: () => setLeftTool(leftTool ? null : "commit") }]}
            bottom={[{ id: "git", icon: "branch", title: `Git (${alt}9)`, active: bottomTool === "git", onClick: () => setBottomTool(bottomTool ? null : "git") }]} />}
          left={leftTool === "commit" ? <ErrorBoundary label="Commit"><CommitPanel /></ErrorBoundary> : null}
          main={<ErrorBoundary label="Editor"><DiffTabs /></ErrorBoundary>}
          bottom={bottomTool ? <ErrorBoundary label="Git"><GitToolWindow /></ErrorBoundary> : null}
          status={<StatusBar />}
        />
      )}
      {repo && readable && <ErrorBoundary label="BranchesPopup"><BranchesPopup /></ErrorBoundary>}
      {repo && readable && <ErrorBoundary label="PushDialog"><PushDialog /></ErrorBoundary>}
      {repo && readable && <ErrorBoundary label="ConflictsDialog"><ConflictsDialog /></ErrorBoundary>}
      {repo && readable && <ErrorBoundary label="MergeWindow"><MergeWindow /></ErrorBoundary>}
      {repo && readable && <ErrorBoundary label="UpdateDialog"><UpdateDialog /></ErrorBoundary>}
      {repo && readable && <ErrorBoundary label="TagDialog"><TagDialog /></ErrorBoundary>}
      {repo && readable && <ErrorBoundary label="StashDialog"><StashDialog /></ErrorBoundary>}
      {repo && readable && ext.overlays.map((O, i) => <ErrorBoundary key={i} label="Dialog"><O /></ErrorBoundary>)}
      <ContextMenu />
      <DialogHost />
      <TrustDialog />
      <Notifications />
    </>
  );
}
