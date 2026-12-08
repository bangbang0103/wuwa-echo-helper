import React from "react";
import type { SubstatItem } from "../../types";
import { Num } from "../primitives/Num";
import { Tooltip } from "../primitives/Tooltip";
import { TierTrack } from "./TierTrack";

export interface SubstatRowProps {
  substat: SubstatItem;
  className?: string;
}

/** 词条行：词条名 / 数值 / 档位轨 / 档位文本 / 单条得分。 */
export const SubstatRow: React.FC<SubstatRowProps> = ({
  substat,
  className,
}) => {
  const slots = substat.total > 0 && substat.total <= 4 ? 4 : 8;

  return (
    <div
      className={["substat-row", className ?? ""].filter(Boolean).join(" ")}
      role="row"
    >
      <span className="substat-row__name" role="cell">
        <Tooltip label={substat.label} whenTruncated block>
          <span className="truncate" data-truncate="true">
            {substat.label}
          </span>
        </Tooltip>
        {substat.weight === 0 ? (
          <span className="substat-row__invalid">无效词条</span>
        ) : null}
      </span>
      <Num
        value={substat.value}
        className="substat-row__value"
        role="cell"
      />
      <span className="substat-row__track" role="cell">
        <TierTrack
          tier={substat.tier}
          total={substat.total}
          weight={substat.weight}
          showText={false}
        />
      </span>
      <Num
        value={`${substat.tier}/${slots}`}
        className="substat-row__tier"
        role="cell"
      />
      <Num
        value={substat.contrib}
        className="substat-row__score"
        role="cell"
      />
    </div>
  );
};
