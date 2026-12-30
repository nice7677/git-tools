import { invoke } from "./invoke";
import type {
  BlameLine, BranchInfo, ConflictSides, CommitInfo, ConflictVersions, FileChange, FileContent, HeadInfo, LogFilter, LogPage, OpKind, OpState,
  RecentProject, StashEntry, StashFile, TagInfo, TrustInfo,
} from "./types";

export const api = {
  openRepo: (path: string) => invoke<string>("open_repo", { path }),
  trustState: (repo: string) => invoke<TrustInfo>("trust_state", { repo }),
  trustSet: (repo: string, trusted: boolean) => invoke<TrustInfo>("trust_set", { repo, trusted }),
  initialRepo: () => invoke<string | null>("initial_repo"),
  recentList: () => invoke<RecentProject[]>("recent_list"),
  recentRemove: (path: string) => invoke<RecentProject[]>("recent_remove", { path }),
  watchRepo: (repo: string) => invoke<void>("watch_repo", { repo }),
  unwatchRepo: () => invoke<void>("unwatch_repo"),
  focusRepoWindow: (repo: string) => invoke<boolean>("focus_repo_window", { repo }),
  installCli: () => invoke<{ path: string; inPath: boolean; dir: string }>("install_cli"),

  status: (repo: string) => invoke<FileChange[]>("status", { repo }),
  commit: (repo: string, message: string, paths: string[], amend: boolean) => invoke<string>("commit", { repo, message, paths, amend }),
  lastCommitMessage: (repo: string) => invoke<string | null>("last_commit_message", { repo }),
  rollback: (repo: string, changes: FileChange[]) => invoke<void>("rollback", { repo, changes }),
  addToVcs: (repo: string, paths: string[]) => invoke<void>("add_to_vcs", { repo, paths }),
  deleteUnversioned: (repo: string, paths: string[]) => invoke<void>("delete_unversioned", { repo, paths }),
  fileContent: (repo: string, rev: string | null, path: string) => invoke<FileContent>("file_content", { repo, rev, path }),

  logLoad: (repo: string, filter: LogFilter) => invoke<number>("log_load", { repo, filter }),
  logPage: (repo: string, start: number, count: number) => invoke<LogPage>("log_page", { repo, start, count }),
  logFind: (repo: string, hashPrefix: string) => invoke<number | null>("log_find", { repo, hashPrefix }),
  commitFiles: (repo: string, hash: string) => invoke<FileChange[]>("commit_files", { repo, hash }),
  reset: (repo: string, hash: string, mode: "soft" | "mixed" | "hard" | "keep") => invoke<void>("reset", { repo, hash, mode }),
  checkoutRevision: (repo: string, hash: string) => invoke<void>("checkout_revision", { repo, hash }),
  authors: (repo: string) => invoke<string[]>("authors", { repo }),

  branches: (repo: string) => invoke<BranchInfo[]>("list_branches", { repo }),
  headInfo: (repo: string) => invoke<HeadInfo>("head_info", { repo }),
  remotes: (repo: string) => invoke<string[]>("remotes", { repo }),
  checkout: (repo: string, name: string, isRemote: boolean) => invoke<void>("checkout", { repo, name, isRemote }),
  createBranch: (repo: string, name: string, startPoint: string | null, checkout: boolean) =>
    invoke<void>("create_branch", { repo, name, startPoint, checkout }),
  deleteBranch: (repo: string, name: string, force: boolean) => invoke<void>("delete_branch", { repo, name, force }),
  renameBranch: (repo: string, old: string, newName: string) => invoke<void>("rename_branch", { repo, old, new: newName }),
  merge: (repo: string, name: string) => invoke<string>("merge", { repo, name }),

  fetch: (repo: string) => invoke<void>("fetch", { repo }),
  pull: (repo: string, rebase: boolean) => invoke<void>("pull", { repo, rebase }),
  push: (repo: string, branch: string, remoteName: string, setUpstream: boolean, force: boolean, tags: boolean) =>
    invoke<void>("push", { repo, branch, remoteName, setUpstream, force, tags }),
  outgoing: (repo: string) => invoke<CommitInfo[]>("outgoing", { repo }),

  operationState: (repo: string) => invoke<OpState | null>("operation_state", { repo }),
  mergeMessage: (repo: string) => invoke<string | null>("merge_message", { repo }),
  continueOp: (repo: string, kind: OpKind) => invoke<string>("continue_op", { repo, kind }),
  abortOp: (repo: string, kind: OpKind) => invoke<void>("abort_op", { repo, kind }),
  skipOp: (repo: string, kind: OpKind) => invoke<string>("skip_op", { repo, kind }),
  rebase: (repo: string, onto: string) => invoke<string>("rebase", { repo, onto }),
  cherryPick: (repo: string, hash: string) => invoke<string>("cherry_pick", { repo, hash }),
  revert: (repo: string, hash: string) => invoke<string>("revert", { repo, hash }),

  conflictVersions: (repo: string, path: string) => invoke<ConflictVersions>("conflict_versions", { repo, path }),
  conflictSides: (repo: string) => invoke<ConflictSides[]>("conflict_sides", { repo }),
  resolveConflict: (repo: string, path: string, content: string) => invoke<void>("resolve_conflict", { repo, path, content }),
  /** returns the files that were not in conflict any more; they are left as they are */
  acceptSide: (repo: string, paths: string[], side: "ours" | "theirs") => invoke<string[]>("accept_side", { repo, paths, side }),

  stashList: (repo: string) => invoke<StashEntry[]>("stash_list", { repo }),
  stashSave: (repo: string, message: string | null, includeUntracked: boolean) => invoke<void>("stash_save", { repo, message, includeUntracked }),
  stashApply: (repo: string, reference: string, pop: boolean) => invoke<string>("stash_apply", { repo, reference, pop }),
  stashDrop: (repo: string, reference: string) => invoke<void>("stash_drop", { repo, reference }),
  stashClear: (repo: string) => invoke<void>("stash_clear", { repo }),
  stashFiles: (repo: string, hash: string) => invoke<StashFile[]>("stash_files", { repo, hash }),

  tags: (repo: string) => invoke<TagInfo[]>("list_tags", { repo }),
  createTag: (repo: string, name: string, target: string, message: string | null) => invoke<void>("create_tag", { repo, name, target, message }),
  deleteTag: (repo: string, name: string) => invoke<void>("delete_tag", { repo, name }),
  pushTag: (repo: string, remoteName: string, name: string) => invoke<void>("push_tag", { repo, remoteName, name }),

  blame: (repo: string, path: string) => invoke<BlameLine[]>("blame", { repo, path }),
};

export function errText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return JSON.stringify(e);
}
