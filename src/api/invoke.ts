import { invoke as tauriInvoke } from "@tauri-apps/api/core";

/** How the backend begins what it refuses in a folder that is not trusted (`src-tauri/src/git/runner.rs`). */
const NOT_TRUSTED = "Folder not trusted: ";
const isRefusal = (e: unknown): e is string => typeof e === "string" && e.startsWith(NOT_TRUSTED);

/** Set by `features/trust/trust.ts`, which needs this module itself. */
export const onRefusal = {
  /** an action needs trust: ask. Resolves to whether the folder is trusted now. */
  ask: async (_repo: string): Promise<boolean> => false,
  /** the folder cannot even be read (its settings changed since it was opened) */
  unreadable: (_repo: string) => {},
};

/** The window says it in another way already. */
export const isUnreadable = (e: unknown) => isRefusal(e) && !e.startsWith(`${NOT_TRUSTED}this action`);

/** Tauri's `invoke`; what is refused for want of trust is done after all if the user then trusts the folder. */
export async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await tauriInvoke<T>(command, args);
  } catch (e) {
    const repo = args?.repo;
    if (!isRefusal(e) || typeof repo !== "string") throw e;
    if (isUnreadable(e)) onRefusal.unreadable(repo);
    else if (await onRefusal.ask(repo)) return tauriInvoke<T>(command, args);
    throw e;
  }
}
