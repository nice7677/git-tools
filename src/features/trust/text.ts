import type { TrustInfo } from "../../api/types";

const list = (names: string[]) => (names.length > 6 ? `${names.slice(0, 6).join(", ")} and ${names.length - 6} more` : names.join(", "));

/** What was found in the folder that Git can start. */
export function found(t: TrustInfo): string[] {
  const out: string[] = [];
  if (t.settings.length) out.push(`Git settings that can start a program: ${list(t.settings)}`);
  if (t.hooks.length) out.push(`Hooks (programs Git starts by itself): ${list(t.hooks)}`);
  if (t.problem) out.push(`The Git settings cannot be read: ${t.problem}`);
  return out;
}

export const CAN_SEE = "You can look at the changes, the history, the branches and the files.";
export const CANNOT_SEE = "Nothing can be shown yet: with these settings, Git could start a program just by listing the changes.";
export const BLOCKED = "Everything that changes something or uses a server is blocked: commit, push, fetch, update, switching branches, merge, rollback, stash.";
