import React from "react";

export interface NumProps {
  /** 接受数字或已格式化字符串（含千分位、符号、比值等）。 */
  value: number | string;
  digits?: number;
  suffix?: string;
  prefix?: string;
  className?: string;
  ariaLabel?: string;
  role?: React.AriaRole;
}

/** 等宽数字：同一列禁止混用精度，单位与正负号格式稳定。 */
export const Num: React.FC<NumProps> = ({
  value,
  digits = 0,
  suffix,
  prefix,
  className,
  ariaLabel,
  role,
}) => {
  const text =
    typeof value === "number"
      ? Number.isFinite(value)
        ? value.toFixed(digits)
        : "—"
      : value;

  return (
    <span
      className={["num", className].filter(Boolean).join(" ")}
      aria-label={ariaLabel}
      role={role}
    >
      {prefix}
      {text}
      {suffix ? <span className="num__suffix">{suffix}</span> : null}
    </span>
  );
};
