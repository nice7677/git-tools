import type { RefLabel } from "../../api/types";
import { Icon } from "../../components/Icon";

const STYLE: Record<RefLabel["kind"], string> = {
  Head: "var(--ref-head)",
  LocalBranch: "var(--ref-local)",
  RemoteBranch: "var(--ref-remote)",
  Tag: "var(--ref-tag)",
};

export function RefBadge({ r }: { r: RefLabel }) {
  const c = STYLE[r.kind];
  return (
    <span title={r.kind === "Head" ? `${r.name} (current)` : r.name} style={{ display: "inline-flex", alignItems: "center", gap: 3, color: c, fontSize: 12, flexShrink: 0, maxWidth: 200 }}>
      <Icon name={r.kind === "Tag" ? "tag" : "branch"} size={12} color={c} />
      <span className="ellipsis">{r.name}</span>
    </span>
  );
}
