import React from "react";
import { Num } from "../primitives/Num";

export interface TierTrackProps {
  tier: number;
  total: number;
  /** 0 权重词条仍显示，但档位轨降为中性色。 */
  weight?: number;
  showText?: boolean;
  className?: string;
}

export function tierSlotCount(total: number): number {
  return total > 0 && total <= 4 ? 4 : 8;
}

function toneFor(tier: number, total: number, weight: number): string {
  if (weight === 0) return "muted";
  const ratio = total > 0 ? tier / total : 0;
  if (ratio >= 0.75) return "gold";
  if (ratio >= 0.5) return "purple";
  return "blue";
}

/** 4 / 8 格档位轨：档位着色，空格可辨认，文本与轨道同时可见。 */
export const TierTrack: React.FC<TierTrackProps> = ({
  tier,
  total,
  weight = 1,
  showText = true,
  className,
}) => {
  const slots = tierSlotCount(total);
  const lit = Math.max(0, Math.min(slots, tier));
  const tone = toneFor(tier, total, weight);

  return (
    <span
      className={[
        "tier-track",
        `tier-track--${tone}`,
        className ?? "",
      ]
        .filter(Boolean)
        .join(" ")}
      role="img"
      aria-label={`档位 ${lit} / ${slots}${weight === 0 ? "，无效词条" : ""}`}
    >
      <span className="tier-track__pips" aria-hidden="true">
        {Array.from({ length: slots }).map((_, index) => (
          <span
            key={index}
            className="tier-track__pip"
            data-lit={index < lit ? "true" : undefined}
          />
        ))}
      </span>
      {showText ? (
        <Num value={`${lit}/${slots}`} className="tier-track__text" />
      ) : null}
    </span>
  );
};
