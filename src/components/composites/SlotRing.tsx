import React, { useEffect, useState } from "react";
import { Node } from "../primitives/Node";

export interface SlotRingProps {
  active?: boolean;
  empty?: boolean;
  cost?: number | null;
  level?: number | null;
  equipped?: boolean;
  echoName?: string;
  echoIconUrl?: string | null;
  className?: string;
}

/**
 * 声骸槽位环：未激活为静态装饰短弧，激活为闭合频率环 + 荧黄描边。
 * 选中态同时具备描边、节点与 COST / 等级文字。
 */
export const SlotRing: React.FC<SlotRingProps> = ({
  active = false,
  empty = false,
  cost,
  level,
  equipped = false,
  echoName,
  echoIconUrl,
  className,
}) => {
  const [iconFailed, setIconFailed] = useState(false);

  useEffect(() => {
    setIconFailed(false);
  }, [echoIconUrl]);

  const showIcon = Boolean(echoIconUrl) && !iconFailed;
  const label = empty
    ? "空槽位"
    : `${echoName ?? "声骸"} · ${cost ?? "?"}-COST · +${level ?? "?"}${
        equipped ? " · 已装备" : ""
      }`;

  return (
    <span
      className={["slot-ring", className ?? ""].filter(Boolean).join(" ")}
      data-active={active ? "true" : undefined}
      data-empty={empty ? "true" : undefined}
      role="img"
      aria-label={label}
      title={label}
    >
      <svg
        className="slot-ring__svg"
        viewBox="0 0 44 44"
        aria-hidden="true"
      >
        {active && !empty ? (
          <circle
            className="slot-ring__circle"
            cx="22"
            cy="22"
            r="19.5"
            fill="none"
          />
        ) : (
          <path
            className="slot-ring__arc"
            d="M 8 15 A 17 17 0 0 1 36 15"
            fill="none"
          />
        )}
      </svg>
      {showIcon ? (
        <img
          className="slot-ring__icon"
          src={echoIconUrl ?? undefined}
          alt=""
          loading="lazy"
          onError={() => setIconFailed(true)}
        />
      ) : (
        <span className="slot-ring__center">
          <span className="slot-ring__cost">
            {empty || cost === undefined || cost === null ? "—" : cost}
          </span>
          <span className="slot-ring__level">
            {empty
              ? "空"
              : level === undefined || level === null
                ? "—"
                : `+${level}`}
          </span>
        </span>
      )}
      {active && !empty ? (
        <span className="slot-ring__focus-node" aria-hidden="true">
          <Node state="active" />
        </span>
      ) : null}
      {equipped && !empty ? (
        <span className="slot-ring__equipped" aria-label="已装备">
          <Node state="complete" />
        </span>
      ) : null}
    </span>
  );
};
