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

/** Checkbox state of a tree node; files in `partial` (only some changes selected) count as mixed. */
export function treeCheckState(files: FileChange[], checked: Set<string>, partial?: Set<string>): "on" | "off" | "mixed" {
  const c = files.filter((f) => checked.has(f.path)).length;
  if (c === 0) return "off";
  if (c < files.length || (partial && files.some((f) => partial.has(f.path)))) return "mixed";
  return "on";
}
