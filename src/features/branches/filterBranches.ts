import type { BranchInfo } from "../../api/types";

export function filterBranches(branches: BranchInfo[], q: string): { local: BranchInfo[]; remote: BranchInfo[] } {
  const needle = q.trim().toLowerCase();
  const match = branches.filter((b) => !needle || b.name.toLowerCase().includes(needle));
  const sort = (list: BranchInfo[]) =>
    [...list].sort((a, b) => (a.isCurrent === b.isCurrent ? a.name.toLowerCase().localeCompare(b.name.toLowerCase()) : a.isCurrent ? -1 : 1));
  return { local: sort(match.filter((b) => !b.isRemote)), remote: sort(match.filter((b) => b.isRemote)) };
}
