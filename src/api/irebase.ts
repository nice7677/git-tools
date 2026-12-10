import { invoke } from "@tauri-apps/api/core";
import type { CommitInfo } from "./types";

export type TodoAction = "Pick" | "Reword" | "Edit" | "Squash" | "Fixup" | "Drop";
export interface TodoEntry { hash: string; action: TodoAction; message: string | null }

export const irebaseApi = {
  /** Commits from `from` (inclusive) up to HEAD, oldest first. */
  rebaseTodo: (repo: string, from: string) => invoke<CommitInfo[]>("rebase_todo", { repo, from }),
  /** Run the rebase; stopping on conflicts or at `edit` resolves (repo is then in rebase state). */
  interactiveRebase: (repo: string, from: string, entries: TodoEntry[]) => invoke<string>("interactive_rebase", { repo, from, entries }),
};
