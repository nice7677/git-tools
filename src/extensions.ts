import type { ReactNode } from "react";
import type { BranchInfo, CommitInfo, DiffRequest, FileChange } from "./api/types";
import type { MenuItem } from "./store";

/**
 * Extension points so features can add menu items, editor tabs and dialogs without editing
 * shared components. Register from a feature's `register.ts`, imported in `features/register.ts`.
 */
export const ext = {
  /** Log: right-click on a commit */
  logCommitMenu: [] as ((c: CommitInfo) => MenuItem[])[],
  /** Commit tool window: right-click on local changes */
  localFileMenu: [] as ((items: FileChange[]) => MenuItem[])[],
  /** Log commit details: right-click on a changed file of that commit */
  commitFileMenu: [] as ((items: FileChange[], commit: CommitInfo) => MenuItem[])[],
  /** Branches popup: submenu of a branch (`close` closes the popup) */
  branchMenu: [] as ((b: BranchInfo, current: string | null, close: () => void) => MenuItem[])[],
  /** Editor-area tabs: `openDiff({ kind: "<key>", ... })` renders `editorTabs[key](req)` */
  editorTabs: {} as Record<string, (req: DiffRequest) => ReactNode>,
  /** Global dialogs/overlays rendered once per window while a repository is open */
  overlays: [] as (() => ReactNode)[],
};

/** Items from all registered contributors, preceded by a separator when there are any. */
export function extraItems<A extends unknown[]>(fns: ((...a: A) => MenuItem[])[], ...args: A): MenuItem[] {
  const items = fns.flatMap((f) => f(...args));
  return items.length ? [{ separator: true }, ...items] : [];
}
