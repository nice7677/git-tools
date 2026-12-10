import type { FileChange } from "../../api/types";

export type GroupId = "conflicts" | "changes" | "unversioned";

export interface TreeNode {
  id: string;
  kind: "group" | "dir" | "file";
  label: string;
  group: GroupId;
  count: number;
  children?: TreeNode[];
  change?: FileChange;
}

const GROUPS: { id: GroupId; label: string; match: (c: FileChange) => boolean }[] = [
  { id: "conflicts", label: "Merge Conflicts", match: (c) => c.kind === "Conflicted" },
  { id: "changes", label: "Changes", match: (c) => c.kind !== "Conflicted" && c.kind !== "Unversioned" },
  { id: "unversioned", label: "Unversioned Files", match: (c) => c.kind === "Unversioned" },
];

const baseName = (p: string) => p.slice(p.lastIndexOf("/") + 1);
const byLabel = (a: TreeNode, b: TreeNode) => a.label.localeCompare(b.label);

function sortNodes(nodes: TreeNode[]): TreeNode[] {
  const dirs = nodes.filter((n) => n.kind === "dir").sort(byLabel);
  const files = nodes.filter((n) => n.kind === "file").sort(byLabel);
  return [...dirs, ...files];
}

function fileNode(group: GroupId, c: FileChange): TreeNode {
  return { id: `${group}:f:${c.path}`, kind: "file", label: baseName(c.path), group, count: 1, change: c };
}

function buildDirs(group: GroupId, changes: FileChange[]): TreeNode[] {
  interface Dir { dirs: Map<string, Dir>; files: FileChange[] }
  const root: Dir = { dirs: new Map(), files: [] };
  for (const c of changes) {
    const parts = c.path.split("/");
    let d = root;
    for (const part of parts.slice(0, -1)) {
      if (!d.dirs.has(part)) d.dirs.set(part, { dirs: new Map(), files: [] });
      d = d.dirs.get(part)!;
    }
    d.files.push(c);
  }
  const convert = (d: Dir, prefix: string): TreeNode[] => {
    const out: TreeNode[] = [];
    for (const [name, sub] of d.dirs) {
      let label = name;
      let path = prefix ? `${prefix}/${name}` : name;
      let cur = sub;
      // compress chains of directories that contain exactly one subdirectory and no files
      while (cur.files.length === 0 && cur.dirs.size === 1) {
        const [n2, s2] = [...cur.dirs][0];
        label += "/" + n2;
        path += "/" + n2;
        cur = s2;
      }
      const children = convert(cur, path);
      out.push({ id: `${group}:d:${path}`, kind: "dir", label, group, count: children.reduce((s, c) => s + c.count, 0), children });
    }
    for (const f of d.files) out.push(fileNode(group, f));
    return sortNodes(out);
  };
  return convert(root, "");
}

export function buildTree(changes: FileChange[], opts: { flat?: boolean } = {}): TreeNode[] {
  const out: TreeNode[] = [];
  for (const g of GROUPS) {
    const items = changes.filter(g.match);
    if (items.length === 0) continue;
    const children = opts.flat ? sortNodes(items.map((c) => fileNode(g.id, c))) : buildDirs(g.id, items);
    out.push({ id: `group:${g.id}`, kind: "group", label: g.label, group: g.id, count: items.length, children });
  }
  return out;
}

export function collectFiles(node: TreeNode): FileChange[] {
  if (node.change) return [node.change];
  return (node.children ?? []).flatMap(collectFiles);
}
