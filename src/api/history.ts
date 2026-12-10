import { invoke } from "@tauri-apps/api/core";
import type { ChangeKind, CommitInfo, FileChange } from "./types";

/** A commit in a file's history; `path` is the file's path in that commit, `origPath` its path in the parent when renamed. */
export interface FileRevision { commit: CommitInfo; path: string; origPath: string | null; kind: ChangeKind }

/** `onlyInA`: commits in a, not in b (`b..a`); `onlyInB`: in b, not in a (`a..b`); `files`: `git diff a b`. */
export interface BranchComparison { onlyInA: CommitInfo[]; onlyInB: CommitInfo[]; files: FileChange[] }

export const historyApi = {
  /** `limit` 0 = all */
  fileHistory: (repo: string, path: string, limit: number) => invoke<FileRevision[]>("file_history", { repo, path, limit }),
  compareBranches: (repo: string, a: string, b: string) => invoke<BranchComparison>("compare_branches", { repo, a, b }),
};
