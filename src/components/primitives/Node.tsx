import React from "react";

export type NodeState = "pending" | "active" | "complete";

export interface NodeProps {
  state?: NodeState;
  size?: "sm" | "lg";
  className?: string;
}

/** 菱形节点：只用于链、同步阶段与选中标记。 */
export const Node: React.FC<NodeProps> = ({
  state = "pending",
  size = "sm",
  className,
}) => (
  <span
    aria-hidden="true"
    className={[
      "node",
      `node--${state}`,
      size === "lg" ? "node--lg" : "",
      className ?? "",
    ]
      .filter(Boolean)
      .join(" ")}
  />
);
