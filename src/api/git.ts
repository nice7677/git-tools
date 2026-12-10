import { invoke } from "@tauri-apps/api/core";
import type {
  BranchInfo, CommitInfo, FileChange, FileContent, HeadInfo, LogFilter, LogPage, RecentProject,
} from "./types";

export const api = {
  openRepo: (path: string) => invoke<string>("open_repo", { path }),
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
  pull: (repo: string) => invoke<void>("pull", { repo }),
  push: (repo: string, branch: string, remoteName: string, setUpstream: boolean, force: boolean) =>
    invoke<void>("push", { repo, branch, remoteName, setUpstream, force }),
  outgoing: (repo: string) => invoke<CommitInfo[]>("outgoing", { repo }),
};

export function errText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return JSON.stringify(e);
}
