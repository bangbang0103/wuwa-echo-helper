import React from "react";
import { Sparkles } from "lucide-react";
import { Icon } from "../primitives/Icon";

export interface SequenceMeterProps {
  /** 0–6 */
  sequence: number;
  className?: string;
}

/** 共鸣链：星芒 + 6 个菱形节点，6 链满级高光。 */
export const SequenceMeter: React.FC<SequenceMeterProps> = ({
  sequence,
  className,
}) => {
  const lit = Math.max(0, Math.min(6, sequence));

  return (
    <span
      className={["sequence-meter", className ?? ""].filter(Boolean).join(" ")}
      data-full={lit >= 6 ? "true" : undefined}
      role="img"
      aria-label={`共鸣链 ${lit} / 6`}
      title={`共鸣链 ${lit} / 6`}
    >
      <span className="sequence-meter__star">
        <Icon as={Sparkles} size="sm" />
      </span>
      <span className="sequence-meter__nodes" aria-hidden="true">
        {Array.from({ length: 6 }).map((_, index) => (
          <span
            key={index}
            className="sequence-meter__node"
            data-lit={index < lit ? "true" : undefined}
          />
        ))}
      </span>
    </span>
  );
};
