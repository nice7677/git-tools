import { ReactNode, useState } from "react";
import { Splitter } from "./Splitter";

/** IntelliJ-like frame: toolbar / [stripe | left tool window | editor] / bottom tool window / status bar */
export function Workbench(props: {
  toolbar: ReactNode; stripe: ReactNode; left: ReactNode | null; main: ReactNode; bottom: ReactNode | null; status: ReactNode;
}) {
  const [leftW, setLeftW] = useState(340);
  const [bottomH, setBottomH] = useState(300);
  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%" }}>
      {props.toolbar}
      <div style={{ flex: 1, display: "flex", minHeight: 0 }}>
        {props.stripe}
        <div style={{ flex: 1, display: "flex", flexDirection: "column", minWidth: 0 }}>
          <div style={{ flex: 1, display: "flex", minHeight: 0 }}>
            {props.left && <>
              <div style={{ width: leftW, minWidth: 200, background: "var(--panel)", display: "flex", flexDirection: "column" }}>
                {props.left}
              </div>
              <Splitter dir="x" onDrag={(d) => setLeftW((w) => Math.max(200, Math.min(900, w + d)))} />
            </>}
            <div style={{ flex: 1, minWidth: 0, display: "flex", flexDirection: "column", background: "var(--bg)" }}>{props.main}</div>
          </div>
          {props.bottom && <>
            <Splitter dir="y" onDrag={(d) => setBottomH((h) => Math.max(120, Math.min(window.innerHeight - 200, h - d)))} />
            <div style={{ height: bottomH, background: "var(--panel)", display: "flex", flexDirection: "column", minHeight: 0 }}>
              {props.bottom}
            </div>
          </>}
        </div>
      </div>
      {props.status}
    </div>
  );
}
