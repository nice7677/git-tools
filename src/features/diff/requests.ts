import type { DiffRequest, FileChange } from "../../api/types";

const base = (p: string) => p.slice(p.lastIndexOf("/") + 1);

/** Working tree vs HEAD for a local change. */
export function localDiff(c: FileChange, hasCommits: boolean): DiffRequest {
  return { title: base(c.path), path: c.path, leftPath: c.origPath ?? c.path, leftRev: hasCommits ? "HEAD" : null, rightRev: null };
}

/** Commit vs its first parent. */
export function commitDiff(c: FileChange, hash: string, parent: string | null): DiffRequest {
  return { title: `${base(c.path)} (${hash.slice(0, 8)})`, path: c.path, leftPath: c.origPath ?? c.path, leftRev: parent, rightRev: hash };
}

/** Working-tree annotation (git blame) tab. */
export function annotateRequest(path: string): DiffRequest {
  return { title: `Annotate: ${base(path)}`, path, leftRev: null, rightRev: null, annotate: true };
}
