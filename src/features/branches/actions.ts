import { api, errText } from "../../api/git";
import type { BranchInfo } from "../../api/types";
import { attempt, confirmDialog, promptDialog, useStore } from "../../store";
import { reportOutcome } from "../merge/opActions";
import { loadUpdatePrefs, runUpdate } from "./UpdateDialog";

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
  const { head, notify, setUpdateOpen } = useStore.getState();
  if (head && !head.branch) { notify("warning", "Can't update: HEAD is detached"); return; }
  if (head && !head.upstream) { notify("warning", "Can't update: no tracked branch", `Branch '${head.branch}' has no upstream. Push it first or set an upstream.`); return; }
  const prefs = loadUpdatePrefs();
  if (prefs.skipDialog) await runUpdate(prefs.rebase);
  else setUpdateOpen(true);
}

export async function rebaseOnto(b: BranchInfo) {
  const current = useStore.getState().head?.branch ?? "HEAD";
  if (!await confirmDialog("Rebase", `Rebase '${current}' onto '${b.name}'?`, { okLabel: "Rebase" })) return;
  try {
    const out = await api.rebase(repo(), b.name);
    reportOutcome("Rebase", out, `Rebased ${current} onto ${b.name}`);
  } catch (e) {
    useStore.getState().notify("error", "Rebase failed", errText(e));
  } finally {
    useStore.getState().refresh();
  }
}

export async function cherryPick(hash: string, subject: string) {
  try {
    const out = await api.cherryPick(repo(), hash);
    reportOutcome("Cherry-pick", out, `Cherry-picked ${hash.slice(0, 8)} ${subject}`);
  } catch (e) {
    useStore.getState().notify("error", "Cherry-pick failed", errText(e));
  } finally {
    useStore.getState().refresh();
  }
}

export async function revertCommit(hash: string, subject: string) {
  if (!await confirmDialog("Revert Commit", `Create a new commit that reverts ${hash.slice(0, 8)} "${subject}"?`, { okLabel: "Revert" })) return;
  try {
    const out = await api.revert(repo(), hash);
    reportOutcome("Revert", out, `Reverted ${hash.slice(0, 8)}`);
  } catch (e) {
    useStore.getState().notify("error", "Revert failed", errText(e));
  } finally {
    useStore.getState().refresh();
  }
}

export async function pushTag(name: string) {
  const remotes = await api.remotes(repo()).catch(() => [] as string[]);
  const remote = remotes.includes("origin") ? "origin" : remotes[0];
  if (!remote) { useStore.getState().notify("warning", "No remotes configured"); return; }
  await attempt("Push tag failed", () => api.pushTag(repo(), remote, name), `Pushed tag ${name} to ${remote}`);
}

export async function deleteTag(name: string) {
  if (!await confirmDialog("Delete Tag", `Delete local tag '${name}'?`, { okLabel: "Delete", danger: true })) return;
  await attempt("Delete tag failed", () => api.deleteTag(repo(), name), `Deleted tag ${name}`);
}

export async function checkoutTag(name: string) {
  if (!await confirmDialog("Checkout Tag", `Checkout tag '${name}'? HEAD will be detached.`, { okLabel: "Checkout" })) return;
  await attempt("Checkout failed", () => api.checkoutRevision(repo(), `refs/tags/${name}^{commit}`), `Checked out ${name}`);
}

export async function fetchAll() {
  await attempt("Fetch failed", () => api.fetch(repo()), "Fetch finished");
}
