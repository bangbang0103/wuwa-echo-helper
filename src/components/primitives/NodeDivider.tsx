import React from "react";
import { Node } from "./Node";

export interface NodeDividerProps {
  className?: string;
}

/** 静态菱形节点分隔线：只强化分区，不承载信息。 */
export const NodeDivider: React.FC<NodeDividerProps> = ({ className }) => (
  <div
    className={["node-divider", className ?? ""].filter(Boolean).join(" ")}
    role="separator"
    aria-hidden="true"
  >
    <span className="node-divider__line" />
    <Node state="pending" />
    <span className="node-divider__line" />
  </div>
);
