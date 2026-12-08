import React from "react";
import { TriangleAlert } from "lucide-react";
import { Icon } from "../primitives/Icon";

export interface WarningLineProps {
  title: string;
  detail?: string;
  action?: React.ReactNode;
  className?: string;
}

/** 异常提示：结论是明确文字，不只用抽象图标。 */
export const WarningLine: React.FC<WarningLineProps> = ({
  title,
  detail,
  action,
  className,
}) => (
  <div
    className={["warning-line", className ?? ""].filter(Boolean).join(" ")}
    role="status"
  >
    <span className="warning-line__icon">
      <Icon as={TriangleAlert} size="sm" />
    </span>
    <p className="warning-line__text">
      <strong>{title}</strong>
      {detail ? <span> · {detail}</span> : null}
    </p>
    {action ? <span className="warning-line__action">{action}</span> : null}
  </div>
);
