import React from "react";
import { CircleCheck, Info, TriangleAlert } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { Icon } from "../primitives/Icon";

export type MainStatTone = "valid" | "caution" | "unknown";

export interface MainStatRowProps {
  mainStatText: string;
  tone: MainStatTone;
  statusText: string;
  className?: string;
}

const TONE_ICON: Record<MainStatTone, LucideIcon> = {
  valid: CircleCheck,
  caution: TriangleAlert,
  unknown: Info,
};

/** 主词条 + 合法性状态：状态始终以文字表达。 */
export const MainStatRow: React.FC<MainStatRowProps> = ({
  mainStatText,
  tone,
  statusText,
  className,
}) => (
  <div
    className={["main-stat-row", className ?? ""].filter(Boolean).join(" ")}
  >
    <span className="main-stat-row__label">主词条</span>
    <span className="main-stat-row__value">{mainStatText || "主词条未知"}</span>
    <span className={`main-stat-row__status main-stat-row__status--${tone}`}>
      <Icon as={TONE_ICON[tone]} size="sm" />
      {statusText}
    </span>
  </div>
);
