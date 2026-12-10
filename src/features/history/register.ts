import { createElement } from "react";
import { ext } from "../../extensions";
import { useStore } from "../../store";
import { CompareView } from "./CompareView";
import { FileHistoryView } from "./FileHistoryView";
import { canShowHistory, compareLabel, compareTab, historyTab, localHistoryPath } from "./requests";

ext.editorTabs["history"] = (req) => createElement(FileHistoryView, { req });
ext.editorTabs["compare"] = (req) => createElement(CompareView, { req });

ext.localFileMenu.push((items) => [
  { label: "Show History", disabled: !canShowHistory(items), onClick: () => useStore.getState().openDiff(historyTab(localHistoryPath(items[0]))) },
]);

ext.commitFileMenu.push((items) => [
  { label: "Show History", disabled: items.length !== 1, onClick: () => useStore.getState().openDiff(historyTab(items[0].path)) },
]);

ext.branchMenu.push((b, current, close) => (b.isCurrent ? [] : [
  { label: compareLabel(current), disabled: !current, onClick: () => { close(); if (current) useStore.getState().openDiff(compareTab(current, b.name)); } },
]));
