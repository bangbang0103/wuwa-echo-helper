import React from "react";
import { Num } from "../primitives/Num";
import { Tooltip } from "../primitives/Tooltip";
import { GradeTag } from "./GradeTag";

export interface RankRowProps {
  rank: number;
  name: string;
  /** 链数、Cost 等可比较的次级信息。 */
  meta: string;
  /** 已格式化数字，右对齐并等宽。 */
  value: string;
  grade: string;
  leading: React.ReactNode;
  current?: boolean;
  onSelect?: () => void;
  selectLabel?: string;
}

/** 榜单行：名次 + 主体 + 关键数字 + 评级；同一列不混精度。 */
export const RankRow: React.FC<RankRowProps> = ({
  rank,
  name,
  meta,
  value,
  grade,
  leading,
  current = false,
  onSelect,
  selectLabel,
}) => {
  const content = (
    <>
      <span className="rank-row__rank">{rank}</span>
      <span className="rank-row__leading">{leading}</span>
      <Tooltip label={name} whenTruncated block>
        <span className="rank-row__name truncate" data-truncate="true">
          {name}
        </span>
      </Tooltip>
      <span className="rank-row__meta">{meta}</span>
      <Num value={value} className="rank-row__value" />
      <span className="rank-row__grade">
        <GradeTag grade={grade} />
      </span>
    </>
  );

  const className = [
    "rank-row",
    current ? "rank-row--current" : "",
  ]
    .filter(Boolean)
    .join(" ");

  if (!onSelect) {
    return <div className={className}>{content}</div>;
  }

  return (
    <button
      type="button"
      className={className}
      onClick={onSelect}
      aria-current={current ? "true" : undefined}
      aria-label={selectLabel ?? `选择 ${name}`}
    >
      {content}
    </button>
  );
};
