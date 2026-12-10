import { ext } from "../../extensions";
import { useStore } from "../../store";
import { InteractiveRebaseDialog } from "./InteractiveRebaseDialog";
import { useIrebaseStore } from "./store";

ext.logCommitMenu.push((c) => [
  {
    label: "Interactively Rebase from Here…",
    disabled: !!useStore.getState().op || c.parents.length > 1,
    onClick: () => useIrebaseStore.getState().open(c),
  },
]);

ext.overlays.push(InteractiveRebaseDialog);
