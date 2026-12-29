import { api, errText } from "../../api/git";
import { onRefusal } from "../../api/invoke";
import type { TrustInfo } from "../../api/types";
import { useStore } from "../../store";

export type TrustAnswer = "trust" | "viewOnly" | "later";

let asking: { repo: string; answer: Promise<boolean> } | null = null;

/** Asks and remembers the answer. `forAction`: something waits for it. Resolves to whether the folder is trusted now. */
export function askTrust(repo: string, info: TrustInfo, forAction: boolean): Promise<boolean> {
  // several things may need it at once
  if (asking?.repo === repo) return asking.answer;
  const answer = new Promise<TrustAnswer>((resolve) => useStore.setState({ trustAsk: { repo, info, forAction, resolve } })).then(async (a) => {
    useStore.setState({ trustAsk: null });
    asking = null;
    // no answer: the question comes again at the next opening
    if (a === "later") return false;
    return setTrust(repo, a === "trust");
  });
  asking = { repo, answer };
  return answer;
}

async function setTrust(repo: string, trusted: boolean): Promise<boolean> {
  try {
    show(repo, await api.trustSet(repo, trusted));
    return trusted;
  } catch (e) {
    useStore.getState().notify("error", "Cannot remember the answer", errText(e));
    return false;
  }
}

function show(repo: string, trust: TrustInfo) {
  const s = useStore.getState();
  if (s.repo !== repo) return;
  useStore.setState({ trust });
  s.refresh();
  s.bump();
}

/** After a repository was opened: every folder is asked about once, also one used before there was this question. */
export async function askAtOpening(repo: string, info: TrustInfo) {
  if (info.trust === "unknown") await askTrust(repo, info, false);
}

/** From the project menu and the banner. */
export async function changeTrust() {
  const { repo, trust } = useStore.getState();
  if (!repo || !trust) return;
  if (trust.trust === "trusted") await setTrust(repo, false);
  else await askTrust(repo, await api.trustState(repo).catch(() => trust), false);
}

onRefusal.ask = async (repo) => {
  try {
    return await askTrust(repo, await api.trustState(repo), true);
  } catch {
    return false; // the refusal itself is shown then
  }
};

onRefusal.unreadable = (repo) => {
  // `show` reads again; only when something is new, or that would go on for ever
  api.trustState(repo).then((t) => {
    if (JSON.stringify(t) !== JSON.stringify(useStore.getState().trust)) show(repo, t);
  }).catch(() => {});
};
