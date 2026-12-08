import React from "react";
import { Num } from "../primitives/Num";

export interface BuffCheckRowProps {
  id: string;
  label: string;
  detail?: string;
  valuePct?: number;
  checked: boolean;
  onChange: (checked: boolean) => void;
}

/** Buff 来源 + 词条 + 勾选；勾选后由父级实时重算。 */
export const BuffCheckRow: React.FC<BuffCheckRowProps> = ({
  id,
  label,
  detail,
  valuePct,
  checked,
  onChange,
}) => (
  <label className="buff-row" htmlFor={id}>
    <input
      id={id}
      className="buff-row__input"
      type="checkbox"
      checked={checked}
      onChange={(event) => onChange(event.target.checked)}
    />
    <span className="buff-row__text">
      <span className="buff-row__label">{label}</span>
      {detail ? <span className="buff-row__detail">{detail}</span> : null}
    </span>
    {typeof valuePct === "number" ? (
      <Num
        value={`+${valuePct.toFixed(0)}%`}
        className="buff-row__value"
      />
    ) : null}
  </label>
);
