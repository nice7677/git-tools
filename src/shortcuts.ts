import { useEffect } from "react";
import { frontModal } from "./components/layers";
import { updateProject } from "./features/branches/actions";
import { isMac, useStore } from "./store";

/** IntelliJ default keymap for the Git actions this app supports. */
export function useShortcuts() {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const s = useStore.getState();
      if (!s.repo || frontModal()) return;
      const mod = isMac ? e.metaKey : e.ctrlKey;
      const toolMod = isMac ? e.metaKey : e.altKey; // Cmd+0 / Alt+0
      const k = e.key.toLowerCase();
      if (mod && !e.shiftKey && !e.altKey && k === "k") { e.preventDefault(); s.focusCommit(); }
      else if (mod && e.shiftKey && k === "k") { e.preventDefault(); s.setPushOpen(true); }
      else if (mod && !e.shiftKey && k === "t") { e.preventDefault(); updateProject(); }
      else if (toolMod && !e.shiftKey && e.code === "Digit0") { e.preventDefault(); s.setLeftTool(s.leftTool ? null : "commit"); }
      else if (toolMod && !e.shiftKey && e.code === "Digit9") { e.preventDefault(); s.setBottomTool(s.bottomTool ? null : "git"); }
      else if (e.ctrlKey && e.shiftKey && e.code === "Backquote") {
        e.preventDefault();
        s.setBranchesOpen(s.branchesOpen ? null : { x: window.innerWidth / 2 - 170, y: 80 });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);
}
