import React from "react";

export type BarTone = "blue" | "success" | "warning" | "danger" | "focus";

export interface BarProps {
  /** 0–1 */
  ratio: number;
  /** 目标刻度 0–1；省略则不绘制。 */
  markerRatio?: number;
  tone?: BarTone;
  className?: string;
  ariaLabel?: string;
}

const clamp01 = (value: number) => Math.min(1, Math.max(0, value));

/** 1–4px 细条：只表达占比或进度，不表达品质。 */
export const Bar: React.FC<BarProps> = ({
  ratio,
  markerRatio,
  tone = "blue",
  className,
  ariaLabel,
}) => {
  const fill = clamp01(ratio) * 100;
  const marker = markerRatio === undefined ? null : clamp01(markerRatio) * 100;

  return (
    <div
      className={["bar", tone === "blue" ? "" : `bar--${tone}`, className ?? ""]
        .filter(Boolean)
        .join(" ")}
      role="img"
      aria-label={ariaLabel}
    >
      <span className="bar__fill" style={{ width: `${fill}%` }} />
      {marker !== null ? (
        <span className="bar__marker" style={{ left: `${marker}%` }} />
      ) : null}
    </div>
  );
};
