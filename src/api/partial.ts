import { invoke } from "@tauri-apps/api/core";

export interface HunkLine {
  kind: " " | "+" | "-";
  /** without the leading marker or the newline */
  text: string;
  oldNo: number | null;
  newNo: number | null;
  /** last line of its side, without a trailing newline */
  noEol: boolean;
}

/** A hunk of the working tree vs HEAD diff of one file. */
export interface Hunk {
  index: number;
  oldStart: number;
  oldLines: number;
  newStart: number;
  newLines: number;
  header: string;
  lines: HunkLine[];
}

/** Per hunk index, the indexes (within hunk.lines) of the +/- lines to commit. */
export interface PartialSelection { path: string; lines: [number, number[]][] }

export const partialApi = {
  fileHunks: (repo: string, path: string) => invoke<Hunk[]>("file_hunks", { repo, path }),
  commitPartial: (repo: string, message: string, amend: boolean, wholePaths: string[], partial: PartialSelection[]) =>
    invoke<string>("commit_partial", { repo, message, amend, wholePaths, partial }),
};
