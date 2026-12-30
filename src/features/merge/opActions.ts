import { api, errText } from "../../api/git";
import type { OpKind, OpState } from "../../api/types";
import { confirmDialog, useStore } from "../../store";

export const OP_VERB: Record<OpKind, string> = { Merge: "merge", Rebase: "rebase", CherryPick: "cherry-pick", Revert: "revert" };

export function opTitle(op: OpState): string {
  switch (op.kind) {
    case "Merge": return `Merging ${op.otherLabel} into ${op.headLabel}`;
    case "Rebase": return `Rebasing ${op.headLabel} onto ${op.otherLabel}`;
    case "CherryPick": return `Cherry-picking ${op.otherLabel} onto ${op.headLabel}`;
    case "Revert": return `Reverting ${op.otherLabel} on ${op.headLabel}`;
  }
}

/** Column labels for the conflict UI. In a rebase git's "ours" is the branch being rebased onto. */
export function sideLabels(op: OpState | null): { ours: string; theirs: string } {
  if (!op) return { ours: "Yours", theirs: "Theirs" };
  if (op.kind === "Rebase") return { ours: `Yours (${op.otherLabel})`, theirs: `Theirs (${op.headLabel})` };
  return { ours: `Yours (${op.headLabel})`, theirs: `Theirs (${op.otherLabel})` };
}

/** Tell which files were left alone as something else has resolved them, or the merge is over. */
export function reportResolved(files: string[]) {
  if (files.length) useStore.getState().notify("info", "Already resolved", `Not in conflict any more, so nothing was changed:\n${files.join("\n")}`);
}

/** Report the outcome of a history command that may stop on conflicts. */
export function reportOutcome(title: string, out: string, done: string) {
  const s = useStore.getState();
  if (/CONFLICT|could not apply|after resolving the conflicts/i.test(out)) {
    s.notify("warning", `${title}: conflicts`, "Resolve the conflicts, then continue.");
    s.setConflictsOpen(true);
  } else s.notify("success", done);
}

async function run(title: string, f: () => Promise<unknown>) {
  const s = useStore.getState();
  try {
    const out = await f();
    if (typeof out === "string") reportOutcome(title, out, `${title} finished`);
    else s.notify("success", `${title} finished`);
  } catch (e) {
    s.notify("error", `${title} failed`, errText(e));
  } finally {
    s.refresh();
  }
}

export async function continueOp(op: OpState) {
  const repo = useStore.getState().repo!;
  await run(`Continue ${OP_VERB[op.kind]}`, () => api.continueOp(repo, op.kind));
}

export async function skipOp(op: OpState) {
  const repo = useStore.getState().repo!;
  await run(`Skip ${OP_VERB[op.kind]}`, () => api.skipOp(repo, op.kind));
}

export async function abortOp(op: OpState) {
  const repo = useStore.getState().repo!;
  if (!await confirmDialog(`Abort ${OP_VERB[op.kind]}`, `${opTitle(op)}.\nAbort and return to the state before the ${OP_VERB[op.kind]}? Changes made while resolving will be lost.`, { okLabel: "Abort", danger: true })) return;
  await run(`Abort ${OP_VERB[op.kind]}`, () => api.abortOp(repo, op.kind));
}
