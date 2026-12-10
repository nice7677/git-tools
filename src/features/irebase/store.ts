import { create } from "zustand";
import type { CommitInfo } from "../../api/types";

interface IrebaseState {
  /** Commit the dialog rebases from (inclusive), or null when closed */
  from: CommitInfo | null;
  open(c: CommitInfo): void;
  close(): void;
}

export const useIrebaseStore = create<IrebaseState>((set) => ({
  from: null,
  open: (c) => set({ from: c }),
  close: () => set({ from: null }),
}));
