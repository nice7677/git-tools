import { create } from "zustand";
import { api, errText } from "./api/git";
import { isUnreadable, onRefusal } from "./api/invoke";
import type { BranchInfo, DiffRequest, FileChange, HeadInfo, OpState, TrustInfo } from "./api/types";

export type NoteKind = "success" | "error" | "info" | "warning";
export interface Note { id: number; kind: NoteKind; title: string; body?: string }
export interface ConsoleEntry { id: number; time: number; line: string; isError: boolean }
export interface MenuItem { label?: string; shortcut?: string; danger?: boolean; disabled?: boolean; separator?: boolean; onClick?: () => void; submenu?: MenuItem[] }

interface DialogReq {
  kind: "confirm" | "prompt";
  title: string;
  message?: string;
  okLabel?: string;
  danger?: boolean;
  initial?: string;
  checkbox?: string;
  checkedDefault?: boolean;
  resolve: (v: { ok: boolean; value: string; checked: boolean }) => void;
}

let seq = 1;

interface AppState {
  repo: string | null;
  trust: TrustInfo | null;
  trustAsk: { repo: string; info: TrustInfo; forAction: boolean; resolve: (a: "trust" | "viewOnly" | "later") => void } | null;
  changes: FileChange[];
  head: HeadInfo | null;
  branches: BranchInfo[];
  /** merge / rebase / cherry-pick / revert in progress */
  op: OpState | null;
  conflictsOpen: boolean;
  mergeFile: string | null;
  tagDialog: { target: string; label: string } | null;
  /** ask the log to select a commit (from Annotate) */
  logSelect: { hash: string; n: number } | null;
  leftTab: "commit" | "stash";
  updateOpen: boolean;
  stashOpen: boolean;
  /** bumps on any repository change (working-tree diffs reload) */
  version: number;
  /** bumps when refs/HEAD change (log reloads) */
  refsVersion: number;
  ops: Record<string, boolean>;

  leftTool: "commit" | null;
  bottomTool: "git" | null;
  bottomTab: "log" | "console";

  diffs: DiffRequest[];
  activeDiff: number;

  notes: Note[];
  consoleLines: ConsoleEntry[];
  menu: { x: number; y: number; items: MenuItem[] } | null;
  dialog: DialogReq | null;
  pushOpen: boolean;
  branchesOpen: { x: number; y: number } | null;
  commitFocus: number;

  setRepo(repo: string | null, trust?: TrustInfo): void;
  refresh(): Promise<void>;
  bump(refs?: boolean): void;
  setOp(op: string, running: boolean): void;
  setLeftTool(t: "commit" | null): void;
  setBottomTool(t: "git" | null, tab?: "log" | "console"): void;
  openDiff(d: DiffRequest): void;
  closeDiff(i: number): void;
  setActiveDiff(i: number): void;
  notify(kind: NoteKind, title: string, body?: string): void;
  dismiss(id: number): void;
  log(line: string, isError: boolean): void;
  clearConsole(): void;
  showMenu(x: number, y: number, items: MenuItem[]): void;
  hideMenu(): void;
  setPushOpen(v: boolean): void;
  setConflictsOpen(v: boolean): void;
  setMergeFile(path: string | null): void;
  setTagDialog(v: { target: string; label: string } | null): void;
  selectInLog(hash: string): void;
  setLeftTab(t: "commit" | "stash"): void;
  setUpdateOpen(v: boolean): void;
  setStashOpen(v: boolean): void;
  setBranchesOpen(v: { x: number; y: number } | null): void;
  focusCommit(): void;
}

export const useStore = create<AppState>((set, get) => ({
  repo: null,
  trust: null,
  trustAsk: null,
  changes: [],
  head: null,
  branches: [],
  op: null,
  conflictsOpen: false,
  mergeFile: null,
  tagDialog: null,
  logSelect: null,
  leftTab: "commit",
  updateOpen: false,
  stashOpen: false,
  version: 0,
  refsVersion: 0,
  ops: {},
  leftTool: "commit",
  bottomTool: "git",
  bottomTab: "log",
  diffs: [],
  activeDiff: -1,
  notes: [],
  consoleLines: [],
  menu: null,
  dialog: null,
  pushOpen: false,
  branchesOpen: null,
  commitFocus: 0,

  setRepo(repo, trust) {
    set({ repo, trust: trust ?? null, changes: [], head: null, branches: [], op: null, conflictsOpen: false, mergeFile: null, diffs: [], activeDiff: -1, consoleLines: [], version: get().version + 1, refsVersion: get().refsVersion + 1 });
    if (repo) {
      api.watchRepo(repo).catch(() => {});
      get().refresh();
    } else {
      api.unwatchRepo().catch(() => {});
    }
  },
  async refresh() {
    const { repo, trust } = get();
    if (!repo) return;
    // perhaps its settings were changed in the meantime
    if (trust && !trust.readable) { onRefusal.unreadable(repo); return; }
    try {
      const [changes, head, branches, op] = await Promise.all([api.status(repo), api.headInfo(repo), api.branches(repo), api.operationState(repo)]);
      if (get().repo === repo) set({ changes, head, branches, op });
    } catch (e) {
      if (!isUnreadable(e)) get().notify("error", "Failed to read repository state", errText(e));
    }
  },
  bump(refs = true) { set({ version: get().version + 1, ...(refs ? { refsVersion: get().refsVersion + 1 } : {}) }); },
  setOp(op, running) { set({ ops: { ...get().ops, [op]: running } }); },
  setLeftTool(t) { set({ leftTool: t }); },
  setBottomTool(t, tab) { set({ bottomTool: t, ...(tab ? { bottomTab: tab } : {}) }); },
  openDiff(d) {
    const diffs = get().diffs;
    const i = diffs.findIndex((x) => x.path === d.path && x.leftRev === d.leftRev && x.rightRev === d.rightRev && !!x.annotate === !!d.annotate && x.kind === d.kind && JSON.stringify(x.data ?? null) === JSON.stringify(d.data ?? null));
    if (i >= 0) set({ activeDiff: i });
    else set({ diffs: [...diffs, d], activeDiff: diffs.length });
  },
  closeDiff(i) {
    const diffs = get().diffs.filter((_, j) => j !== i);
    let a = get().activeDiff;
    if (a >= diffs.length) a = diffs.length - 1;
    else if (i < a) a -= 1;
    set({ diffs, activeDiff: a });
  },
  setActiveDiff(i) { set({ activeDiff: i }); },
  notify(kind, title, body) {
    const id = seq++;
    set({ notes: [...get().notes, { id, kind, title, body }] });
    if (kind !== "error") setTimeout(() => get().dismiss(id), 5000);
  },
  dismiss(id) { set({ notes: get().notes.filter((n) => n.id !== id) }); },
  log(line, isError) {
    const lines = get().consoleLines;
    const next = [...lines, { id: seq++, time: Date.now(), line, isError }];
    set({ consoleLines: next.length > 5000 ? next.slice(-5000) : next });
  },
  clearConsole() { set({ consoleLines: [] }); },
  showMenu(x, y, items) { set({ menu: { x, y, items } }); },
  hideMenu() { set({ menu: null }); },
  setPushOpen(v) { set({ pushOpen: v }); },
  setConflictsOpen(v) { set({ conflictsOpen: v }); },
  setMergeFile(path) { set({ mergeFile: path }); },
  setTagDialog(v) { set({ tagDialog: v }); },
  selectInLog(hash) { set({ logSelect: { hash, n: (get().logSelect?.n ?? 0) + 1 }, bottomTool: "git", bottomTab: "log" }); },
  setLeftTab(t) { set({ leftTab: t, leftTool: "commit" }); },
  setUpdateOpen(v) { set({ updateOpen: v }); },
  setStashOpen(v) { set({ stashOpen: v }); },
  setBranchesOpen(v) { set({ branchesOpen: v }); },
  focusCommit() { set({ leftTool: "commit", commitFocus: get().commitFocus + 1 }); },
}));

function openDialog(req: Omit<DialogReq, "resolve">) {
  return new Promise<{ ok: boolean; value: string; checked: boolean }>((resolve) => {
    useStore.setState({ dialog: { ...req, resolve } });
  });
}

export async function confirmDialog(title: string, message: string, opts: { okLabel?: string; danger?: boolean } = {}) {
  return (await openDialog({ kind: "confirm", title, message, ...opts })).ok;
}

export async function promptDialog(title: string, message: string, initial = "", opts: { okLabel?: string; checkbox?: string; checkedDefault?: boolean } = {}) {
  const r = await openDialog({ kind: "prompt", title, message, initial, ...opts });
  return r.ok ? { value: r.value, checked: r.checked } : null;
}

/** Run an action, showing an error balloon on failure. Returns true on success. */
export async function attempt(title: string, f: () => Promise<unknown>, success?: string): Promise<boolean> {
  try {
    await f();
    if (success) useStore.getState().notify("success", success);
    return true;
  } catch (e) {
    useStore.getState().notify("error", title, errText(e));
    return false;
  } finally {
    useStore.getState().refresh();
  }
}

export const isMac = typeof navigator !== "undefined" && /Mac/i.test(navigator.platform || navigator.userAgent);
export const modKey = isMac ? "⌘" : "Ctrl+";
