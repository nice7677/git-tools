import { api, errText } from "../../api/git";
import type { BranchInfo } from "../../api/types";
import { attempt, confirmDialog, promptDialog, useStore } from "../../store";

const repo = () => useStore.getState().repo!;

export async function checkoutBranch(b: BranchInfo) {
  await attempt("Checkout failed", () => api.checkout(repo(), b.name, b.isRemote), `Checked out ${b.isRemote ? b.name.slice(b.name.indexOf("/") + 1) : b.name}`);
}

export async function newBranch(startPoint: string | null) {
  const r = await promptDialog("Create New Branch", startPoint ? `New branch from '${startPoint}':` : "New branch name:", "", { okLabel: "Create", checkbox: "Checkout branch", checkedDefault: true });
  if (!r) return;
  await attempt("Branch creation failed", () => api.createBranch(repo(), r.value, startPoint, r.checked), `Branch ${r.value} created`);
}

export async function mergeIntoCurrent(b: BranchInfo) {
  const current = useStore.getState().head?.branch ?? "HEAD";
  const { notify, refresh } = useStore.getState();
  try {
    const out = await api.merge(repo(), b.name);
    if (/CONFLICT/.test(out)) notify("warning", "Merge conflicts", `Merging ${b.name} into ${current} produced conflicts. Resolve them, then commit.`);
    else if (/Already up to date/i.test(out)) notify("info", "Already up to date");
    else notify("success", `Merged ${b.name} into ${current}`);
  } catch (e) {
    notify("error", "Merge failed", errText(e));
  } finally {
    refresh();
  }
}

export async function renameBranch(b: BranchInfo) {
  const r = await promptDialog("Rename Branch", `Rename branch '${b.name}' to:`, b.name, { okLabel: "Rename" });
  if (!r || r.value === b.name) return;
  await attempt("Rename failed", () => api.renameBranch(repo(), b.name, r.value), `Branch renamed to ${r.value}`);
}

export async function deleteBranch(b: BranchInfo) {
  if (!await confirmDialog("Delete Branch", `Delete branch '${b.name}'?`, { okLabel: "Delete", danger: true })) return;
  const { notify, refresh } = useStore.getState();
  try {
    await api.deleteBranch(repo(), b.name, false);
    notify("success", `Deleted branch ${b.name}`);
  } catch (e) {
    const msg = errText(e);
    if (/not fully merged/i.test(msg)) {
      if (await confirmDialog("Branch Not Fully Merged", `Branch '${b.name}' is not fully merged.\nCommits on it will be lost if you delete it. Delete anyway?`, { okLabel: "Force Delete", danger: true })) {
        await attempt("Delete failed", () => api.deleteBranch(repo(), b.name, true), `Deleted branch ${b.name}`);
      }
    } else notify("error", "Delete failed", msg);
  } finally {
    refresh();
  }
}

export async function updateProject() {
  const { head, notify } = useStore.getState();
  if (head && !head.branch) { notify("warning", "Can't update: HEAD is detached"); return; }
  if (head && !head.upstream) { notify("warning", "Can't update: no tracked branch", `Branch '${head.branch}' has no upstream. Push it first or set an upstream.`); return; }
  await attempt("Update failed", () => api.pull(repo(), false), "Project updated");
}

export async function fetchAll() {
  await attempt("Fetch failed", () => api.fetch(repo()), "Fetch finished");
}
