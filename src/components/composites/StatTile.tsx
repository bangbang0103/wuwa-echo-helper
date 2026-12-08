import React from "react";
import { Bar, type BarTone } from "../primitives/Bar";
import { Num } from "../primitives/Num";

export interface StatTileProps {
  label: string;
  value: number;
  digits?: number;
  suffix?: string;
  hint?: string;
  /** 0–1 */
  ratio: number;
  /** 0–1 */
  markerRatio?: number;
  tone?: BarTone;
}

/** 数值块：标签 + 数值 + 细条，不承载结论。 */
export const StatTile: React.FC<StatTileProps> = ({
  label,
  value,
  digits = 1,
  suffix,
  hint,
  ratio,
  markerRatio,
  tone = "blue",
}) => (
  <div className="stat-tile">
    <span className="stat-tile__label">
      <span>{label}</span>
      {hint ? <span className="stat-tile__hint">{hint}</span> : null}
    </span>
    <Num
      className="stat-tile__value"
      value={value}
      digits={digits}
      suffix={suffix}
      ariaLabel={`${label} ${value.toFixed(digits)}${suffix ?? ""}`}
    />
    <Bar
      ratio={ratio}
      markerRatio={markerRatio}
      tone={tone}
      ariaLabel={`${label} 占比`}
    />
  </div>
);
