import React from "react";
import { Sword } from "lucide-react";
import { Icon } from "../primitives/Icon";

export interface ResonanceMeterProps {
  /** 1–5 */
  rank: number;
  className?: string;
}

/** 武器谐振：剑刃 + 5 段充能条，满阶高光。 */
export const ResonanceMeter: React.FC<ResonanceMeterProps> = ({
  rank,
  className,
}) => {
  const lit = Math.max(0, Math.min(5, rank));

  return (
    <span
      className={["resonance-meter", className ?? ""].filter(Boolean).join(" ")}
      data-full={lit >= 5 ? "true" : undefined}
      role="img"
      aria-label={`武器谐振 ${lit} / 5`}
      title={`武器谐振 ${lit} / 5`}
    >
      <span className="resonance-meter__sword">
        <Icon as={Sword} size="sm" />
      </span>
      <span className="resonance-meter__bars" aria-hidden="true">
        {Array.from({ length: 5 }).map((_, index) => (
          <span
            key={index}
            className="resonance-meter__bar"
            data-lit={index < lit ? "true" : undefined}
          />
        ))}
      </span>
    </span>
  );
};
