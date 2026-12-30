import { create } from "zustand";

/** True while a conflict is being resolved and until the new state of the files is known. */
export const useResolving = create<{ busy: boolean }>(() => ({ busy: false }));

/** Runs `resolve`, then `refresh`. Does nothing when another conflict is still being resolved. */
export async function resolving(resolve: () => Promise<void>, refresh: () => Promise<void>) {
  if (useResolving.getState().busy) return;
  useResolving.setState({ busy: true });
  try {
    await resolve();
    await refresh();
  } finally {
    useResolving.setState({ busy: false });
  }
}
