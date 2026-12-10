import type { TodoAction, TodoEntry } from "../../api/irebase";
import type { CommitInfo } from "../../api/types";

export interface PlanRow {
  hash: string;
  shortHash: string;
  subject: string;
  action: TodoAction;
  /** New message, used only when `action` is "Reword" */
  message: string;
}

export const ACTIONS: TodoAction[] = ["Pick", "Reword", "Edit", "Squash", "Fixup", "Drop"];

export function fullMessage(c: CommitInfo): string {
  return c.body ? `${c.subject}\n\n${c.body}` : c.subject;
}

/** Every commit picked, oldest first (the order `rebase_todo` returns). */
export function initialPlan(commits: CommitInfo[]): PlanRow[] {
  return commits.map((c) => ({ hash: c.hash, shortHash: c.shortHash, subject: c.subject, action: "Pick", message: fullMessage(c) }));
}

/** Move row `index` by `delta` (-1 up, +1 down). Out-of-bounds moves return the same array. */
export function moveRow(rows: PlanRow[], index: number, delta: number): PlanRow[] {
  const to = index + delta;
  if (index < 0 || index >= rows.length || to < 0 || to >= rows.length) return rows;
  const next = rows.slice();
  const [r] = next.splice(index, 1);
  next.splice(to, 0, r);
  return next;
}

export function setAction(rows: PlanRow[], index: number, action: TodoAction): PlanRow[] {
  return rows.map((r, i) => (i === index ? { ...r, action } : r));
}

export function setMessage(rows: PlanRow[], index: number, message: string): PlanRow[] {
  return rows.map((r, i) => (i === index ? { ...r, message } : r));
}

/** Why the plan can't run, or null when it can. */
export function validatePlan(rows: PlanRow[]): string | null {
  if (rows.length === 0) return "Nothing to rebase";
  const first = rows.find((r) => r.action !== "Drop");
  if (first && (first.action === "Squash" || first.action === "Fixup")) {
    return `The first commit can't be ${first.action === "Squash" ? "squashed" : "fixed up"}: there is no previous commit`;
  }
  const empty = rows.find((r) => r.action === "Reword" && !r.message.trim());
  if (empty) return `Enter a commit message for ${empty.shortHash}`;
  return null;
}

export function toEntries(rows: PlanRow[]): TodoEntry[] {
  return rows.map((r) => ({ hash: r.hash, action: r.action, message: r.action === "Reword" ? r.message : null }));
}

export type Outcome = "conflict" | "edit" | "execFailed" | "done";

/** What git's output says happened (the repo stays in rebase state for all but "done"). */
export function classifyOutcome(out: string): Outcome {
  if (/CONFLICT|could not apply|after resolving the conflicts/i.test(out)) return "conflict";
  if (/execution failed/i.test(out)) return "execFailed";
  if (/Stopped at [0-9a-f]+/.test(out)) return "edit";
  return "done";
}

/** True when running the plan would change nothing. */
export function isNoop(rows: PlanRow[], commits: CommitInfo[]): boolean {
  return rows.length === commits.length && rows.every((r, i) => r.action === "Pick" && r.hash === commits[i].hash);
}
