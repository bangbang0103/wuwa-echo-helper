import React from "react";
import { ArrowRight } from "lucide-react";
import type { HudSlotCompare, HudState } from "../../types";
import { Avatar } from "../primitives/Avatar";
import { GradeTag } from "./GradeTag";
import { Icon } from "../primitives/Icon";
import { Num } from "../primitives/Num";
import { DeltaValue } from "./DeltaValue";

export interface HudContextProps {
  hud: HudState;
  onOpenDashboard: () => void;
}

const SlotCard: React.FC<{
  label: string;
  name: string | null;
  iconUrl: string | null;
  score: number | null;
  grade: string | null;
}> = ({ label, name, iconUrl, score, grade }) => (
  <div className="hud-slot-card">
    <span className="hud-slot-card__label">{label}</span>
    <span className="hud-slot-card__identity">
      <Avatar src={iconUrl} name={name ?? "空槽位"} size="sm" />
      <span title={name ?? "空槽位"}>{name ?? "空槽位"}</span>
    </span>
    <span className="hud-slot-card__score">
      <Num value={score === null ? "—" : score.toFixed(1)} />
      {grade ? <GradeTag grade={grade} /> : null}
    </span>
  </div>
);

const slotCompareDelta = (compare: HudSlotCompare) =>
  compare.currentScore === null
    ? compare.candidateScore
    : compare.candidateScore - compare.currentScore;

/** 背包模式下的跨角色推荐与同 Cost A/B 替换预览。 */
export const HudContext: React.FC<HudContextProps> = ({
  hud,
  onOpenDashboard,
}) => {
  const compare = hud.slotCompare ?? null;
  if (hud.mode !== "backpack" || (hud.matches.length === 0 && !compare)) {
    return null;
  }

  return (
    <section className="hud-context" aria-label="上下文推荐">
      <div className="hud-section-title">
        <span>最适配角色</span>
        <span>跨角色</span>
      </div>
      {hud.matches.length > 0 ? (
        <div className="hud-matches">
          {hud.matches.slice(0, 3).map((match) => (
            <span className="hud-match" key={match.characterId}>
              <Avatar src={match.avatarUrl} name={match.characterName} size="sm" />
              <span className="hud-match__name" title={match.characterName}>
                {match.characterName}
              </span>
              <Num value={match.score} className="hud-match__score" />
              <GradeTag grade={match.grade} />
            </span>
          ))}
        </div>
      ) : (
        <p className="hud-empty">暂无跨角色推荐。</p>
      )}

      {compare ? (
        <div className="hud-compare">
          <div className="hud-section-title">
            <span>{compare.cost}-COST 槽位替换</span>
            <button
              type="button"
              className="hud-link"
              onClick={onOpenDashboard}
            >
              主面板 <Icon as={ArrowRight} size="sm" />
            </button>
          </div>
          <div className="hud-compare__cards">
            <SlotCard
              label="A 当前"
              name={compare.currentName}
              iconUrl={compare.currentIconUrl}
              score={compare.currentScore}
              grade={compare.currentGrade}
            />
            <SlotCard
              label="B 候选"
              name={compare.candidateName}
              iconUrl={compare.candidateIconUrl}
              score={compare.candidateScore}
              grade={compare.candidateGrade}
            />
          </div>
          <DeltaValue
            delta={slotCompareDelta(compare)}
            suffix=" 分"
            label="替换收益"
          />
        </div>
      ) : null}
    </section>
  );
};
