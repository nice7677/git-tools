export type ChangeKind = "Modified" | "Added" | "Deleted" | "Renamed" | "Unversioned" | "Conflicted";
export interface FileChange { path: string; origPath: string | null; kind: ChangeKind }
export type RefKind = "Head" | "LocalBranch" | "RemoteBranch" | "Tag";
export interface RefLabel { name: string; kind: RefKind }
export interface CommitInfo {
  hash: string; shortHash: string; parents: string[]; authorName: string; authorEmail: string;
  authorTime: number; subject: string; body: string; refs: RefLabel[];
}
export interface GraphEdge { fromLane: number; toLane: number; color: number }
export interface GraphRow { lane: number; color: number; edgesUp: GraphEdge[]; edgesDown: GraphEdge[] }
export interface LogFilter { text: string | null; branch: string | null; author: string | null }
export interface LogPage { total: number; start: number; commits: CommitInfo[]; graph: GraphRow[] | null }
export type FileContent = { type: "Text"; text: string } | { type: "Binary" } | { type: "TooLarge"; size: number } | { type: "Missing" };
export interface BranchInfo {
  name: string; isRemote: boolean; isCurrent: boolean; upstream: string | null; ahead: number; behind: number; lastCommitTime: number;
}
export interface HeadInfo {
  branch: string | null; detachedHash: string | null; ahead: number; behind: number; upstream: string | null; hasCommits: boolean;
}
export interface RecentProject { path: string; name: string; openedAt: number }
/** leftRev/rightRev: git revision; rightRev null = working tree; leftRev null = empty (no base) */
export interface DiffRequest {
  title: string; path: string; leftPath?: string; leftRev: string | null; rightRev: string | null; annotate?: boolean;
  /** custom editor tab registered in `ext.editorTabs` */
  kind?: string;
  /** free-form data for custom tabs */
  data?: Record<string, string>;
}

export type OpKind = "Merge" | "Rebase" | "CherryPick" | "Revert";
export interface OpState { kind: OpKind; headLabel: string; otherLabel: string }
export interface ConflictVersions { base: string | null; ours: string | null; theirs: string | null; merged: string }
export interface StashEntry { index: number; reference: string; hash: string; message: string; branch: string; time: number }
export interface StashFile { change: FileChange; untracked: boolean }
export interface TagInfo { name: string; target: string; annotated: boolean; message: string; time: number }
export interface BlameLine { hash: string; author: string; time: number; summary: string }
export type SideStatus = "Modified" | "Added" | "Deleted";
export interface ConflictSides { path: string; ours: SideStatus; theirs: SideStatus }

/** Whether git may run what the folder brings along, and what of that there is. */
export interface TrustInfo {
  trust: "unknown" | "trusted" | "restricted";
  /** changes, history and the like can be shown now */
  readable: boolean;
  settings: string[];
  hooks: string[];
  problem: string | null;
}
