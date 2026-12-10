import type { Hunk, PartialSelection } from "../../api/partial";
import type { FileChange } from "../../api/types";

/** Selected +/- lines of one file: hunk index → sorted line indexes within `hunk.lines`. */
export type Sel = Record<number, number[]>;

/** A contiguous run of changed lines inside a hunk, shown with one checkbox. */
export interface Block {
  hunk: number;
  lines: number[];
  /** 1-based line in the working-tree (modified) file where the block's checkbox is shown */
  anchor: number;
}

export const changedLines = (h: Hunk): number[] => h.lines.flatMap((l, i) => (l.kind === " " ? [] : [i]));

export function allSelected(hunks: Hunk[]): Sel {
  const s: Sel = {};
  for (const h of hunks) {
    const c = changedLines(h);
    if (c.length) s[h.index] = c;
  }
  return s;
}

/** Default selection of a file without a partial selection: everything if its file checkbox is on. */
export const initialSelection = (hunks: Hunk[], fileChecked: boolean): Sel => (fileChecked ? allSelected(hunks) : {});

export function isSelected(sel: Sel, hunk: number, line: number): boolean {
  return sel[hunk]?.includes(line) ?? false;
}

export function selectionState(hunks: Hunk[], sel: Sel): "all" | "none" | "partial" {
  let on = 0, total = 0;
  for (const h of hunks) {
    for (const i of changedLines(h)) {
      total++;
      if (isSelected(sel, h.index, i)) on++;
    }
  }
  return on === 0 ? "none" : on === total ? "all" : "partial";
}

/** Toggle a set of lines of one hunk: deselect them when all are selected, otherwise select them all. */
export function toggleLines(sel: Sel, hunk: number, lines: number[]): Sel {
  const cur = new Set(sel[hunk] ?? []);
  const allOn = lines.every((l) => cur.has(l));
  for (const l of lines) { if (allOn) cur.delete(l); else cur.add(l); }
  const next: Sel = { ...sel };
  if (cur.size) next[hunk] = [...cur].sort((a, b) => a - b);
  else delete next[hunk];
  return next;
}

export function changeBlocks(hunks: Hunk[]): Block[] {
  const out: Block[] = [];
  for (const h of hunks) {
    let i = 0;
    while (i < h.lines.length) {
      if (h.lines[i].kind === " ") { i++; continue; }
      const lines: number[] = [];
      while (i < h.lines.length && h.lines[i].kind !== " ") lines.push(i++);
      const added = lines.find((k) => h.lines[k].kind === "+");
      let anchor: number;
      if (added !== undefined) anchor = h.lines[added].newNo ?? 1;
      else {
        // deletion only: the next line in the new file, or at the end of the file the previous one
        const next = h.lines.slice(i).find((l) => l.newNo !== null)?.newNo;
        const prev = h.lines.slice(0, lines[0]).reverse().find((l) => l.newNo !== null)?.newNo;
        anchor = next ?? prev ?? 1;
      }
      out.push({ hunk: h.index, lines, anchor });
    }
  }
  return out;
}

export function blockState(sel: Sel, b: Block): "on" | "off" | "mixed" {
  const on = b.lines.filter((l) => isSelected(sel, b.hunk, l)).length;
  return on === 0 ? "off" : on === b.lines.length ? "on" : "mixed";
}

export function toPartialSelection(path: string, sel: Sel): PartialSelection {
  const lines = Object.entries(sel)
    .map(([h, ls]) => [Number(h), [...ls].sort((a, b) => a - b)] as [number, number[]])
    .filter(([, ls]) => ls.length > 0)
    .sort((a, b) => a[0] - b[0]);
  return { path, lines };
}

/** Identifies a diff; a selection made for other hunks must not be applied. */
export function hunksSignature(hunks: Hunk[]): string {
  let hash = 5381;
  const add = (s: string) => { for (let i = 0; i < s.length; i++) hash = ((hash * 33) ^ s.charCodeAt(i)) >>> 0; };
  for (const h of hunks) {
    add(`@${h.oldStart},${h.oldLines},${h.newStart},${h.newLines}`);
    for (const l of h.lines) add(l.kind + l.text + (l.noEol ? "\\" : "") + "\n");
  }
  return `${hunks.length}:${hash.toString(36)}`;
}

/** Drop selections of files that disappeared from the changes or are not plain modifications any more. */
export function pruneSelections<T>(sel: Record<string, T>, changes: FileChange[]): Record<string, T> {
  const modified = new Set(changes.filter((c) => c.kind === "Modified").map((c) => c.path));
  const keys = Object.keys(sel);
  if (keys.every((k) => modified.has(k))) return sel;
  const next: Record<string, T> = {};
  for (const k of keys) if (modified.has(k)) next[k] = sel[k];
  return next;
}
