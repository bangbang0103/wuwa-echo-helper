import React from "react";

export interface DeltaValueProps {
  delta: number;
  suffix?: string;
  label?: string;
  digits?: number;
  className?: string;
}

/** 替换收益：符号 + 文字 + 颜色三重表达。 */
export const DeltaValue: React.FC<DeltaValueProps> = ({
  delta,
  suffix = "",
  label = "替换收益",
  digits = 1,
  className,
}) => {
  const rounded = Number.isFinite(delta) ? delta : 0;
  const tone = rounded > 0 ? "positive" : rounded < 0 ? "negative" : "neutral";
  const direction =
    rounded > 0 ? "提升" : rounded < 0 ? "下降" : "持平";
  const sign = rounded > 0 ? "+" : rounded < 0 ? "−" : "";

  return (
    <span
      className={["delta-value", `delta-value--${tone}`, className ?? ""]
        .filter(Boolean)
        .join(" ")}
    >
      <span className="delta-value__label">{label}</span>
      <span className="delta-value__number num">
        {sign}
        {Math.abs(rounded).toFixed(digits)}
        {suffix}
      </span>
      <span className="delta-value__direction">{direction}</span>
    </span>
  );
};
