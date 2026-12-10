import type { FileChange } from "../../api/types";

/** Checkbox state after a refresh: keep choices for known paths, check new tracked changes, never auto-check unversioned. */
export function nextChecked(prev: Set<string>, known: Set<string>, changes: FileChange[]): Set<string> {
  const next = new Set<string>();
  for (const c of changes) {
    if (prev.has(c.path)) next.add(c.path);
    else if (!known.has(c.path) && c.kind !== "Unversioned") next.add(c.path);
  }
  return next;
}
