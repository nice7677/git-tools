import type { DiffRequest, FileChange } from "../../api/types";
import type { FileRevision } from "../../api/history";

const base = (p: string) => p.slice(p.lastIndexOf("/") + 1);

/** Editor tab showing the history of `path`. */
export function historyTab(path: string): DiffRequest {
  return { kind: "history", title: `History: ${base(path)}`, path, leftRev: null, rightRev: null };
}

/** Editor tab comparing branch `other` with the current branch. */
export function compareTab(current: string, other: string): DiffRequest {
  return { kind: "compare", title: `Compare: ${current} ↔ ${other}`, path: "", leftRev: null, rightRev: null, data: { a: current, b: other } };
}

export const compareLabel = (current: string | null) => `Compare with '${current ?? "HEAD"}'`;

/** The file as changed by one revision, against that revision's first parent. */
export function revisionDiff(r: FileRevision): DiffRequest {
  const { hash } = r.commit;
  const noParent = r.kind === "Added" || r.commit.parents.length === 0;
  return { title: `${base(r.path)} (${hash.slice(0, 8)})`, path: r.path, leftPath: r.origPath ?? r.path, leftRev: noParent ? null : `${hash}^1`, rightRev: hash };
}

/** A file that differs between the tips of branches `a` (left) and `b` (right). */
export function compareFileDiff(c: FileChange, a: string, b: string): DiffRequest {
  return { title: `${base(c.path)} (${a} ↔ ${b})`, path: c.path, leftPath: c.origPath ?? c.path, leftRev: a, rightRev: b };
}

/** "Show History" needs exactly one file that already exists in the repository history. */
export const canShowHistory = (items: FileChange[]) => items.length === 1 && items[0].kind !== "Unversioned" && items[0].kind !== "Added";

/** History of a local change follows its committed path (a staged rename is not in HEAD yet). */
export const localHistoryPath = (c: FileChange) => c.origPath ?? c.path;

/** The revision's path when it differs from the file the history was opened for (it was renamed since). */
export const renamedFrom = (r: FileRevision, path: string) => (r.path !== path ? r.path : null);
