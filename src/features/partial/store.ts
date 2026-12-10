import { create } from "zustand";
import type { Hunk } from "../../api/partial";
import type { FileChange } from "../../api/types";
import { nextChecked } from "../commit/checkState";
import { hunksSignature, pruneSelections, selectionState, type Sel } from "./selection";

/**
 * Which local changes go into the next commit: the Commit tool window's file checkboxes plus, for
 * files where the user picked single change blocks / lines in the diff, the selected lines.
 * A file without an entry in `selections` is committed whole when checked.
 * Lives here (not in CommitPanel state) because the diff viewer reads and changes it too.
 */
interface PartialState {
  checked: Set<string>;
  /** paths seen at the previous refresh (new tracked changes start checked) */
  known: Set<string>;
  selections: Record<string, Sel>;
  /** hunksSignature of the diff each selection was made on */
  sigs: Record<string, string>;
  /** after a status refresh: keep choices, check new tracked changes, drop selections of vanished files */
  syncChanges(changes: FileChange[]): void;
  /** file checkbox: also resets the file's partial selection */
  setChecked(paths: string[], value: boolean): void;
  /** selection made in the diff; selecting everything / nothing turns into a plain checked / unchecked file */
  setSelection(path: string, hunks: Hunk[], sel: Sel): void;
  /** forget partial selections (all when `paths` is omitted) */
  clearSelections(paths?: string[]): void;
}

const without = <T,>(rec: Record<string, T>, paths: string[]): Record<string, T> => {
  if (!paths.some((p) => p in rec)) return rec;
  const next = { ...rec };
  for (const p of paths) delete next[p];
  return next;
};

export const usePartial = create<PartialState>((set, get) => ({
  checked: new Set(),
  known: new Set(),
  selections: {},
  sigs: {},

  syncChanges(changes) {
    const { checked, known, selections, sigs } = get();
    const nextSel = pruneSelections(selections, changes);
    set({
      checked: nextChecked(checked, known, changes),
      known: new Set(changes.map((c) => c.path)),
      selections: nextSel,
      sigs: nextSel === selections ? sigs : pruneSelections(sigs, changes),
    });
  },

  setChecked(paths, value) {
    const s = new Set(get().checked);
    for (const p of paths) { if (value) s.add(p); else s.delete(p); }
    set({ checked: s, selections: without(get().selections, paths), sigs: without(get().sigs, paths) });
  },

  setSelection(path, hunks, sel) {
    const state = selectionState(hunks, sel);
    const checked = new Set(get().checked);
    if (state === "none") checked.delete(path); else checked.add(path);
    if (state === "partial") {
      set({ checked, selections: { ...get().selections, [path]: sel }, sigs: { ...get().sigs, [path]: hunksSignature(hunks) } });
    } else {
      set({ checked, selections: without(get().selections, [path]), sigs: without(get().sigs, [path]) });
    }
  },

  clearSelections(paths) {
    if (!paths) set({ selections: {}, sigs: {} });
    else set({ selections: without(get().selections, paths), sigs: without(get().sigs, paths) });
  },
}));
