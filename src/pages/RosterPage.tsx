import React from "react";
import { ArrowRight } from "lucide-react";
import {
  compareByPersonalPower,
  formatScore,
  type RosterCharacter,
} from "../types";
import { Avatar } from "../components/primitives/Avatar";
import { Button } from "../components/primitives/Button";
import { ElementBadge } from "../components/primitives/ElementBadge";
import { Num } from "../components/primitives/Num";
import { Tooltip } from "../components/primitives/Tooltip";
import { NodeDivider } from "../components/primitives/NodeDivider";
import { CharacterCard } from "../components/composites/CharacterCard";
import { EmptyState } from "../components/composites/EmptyState";
import { GradeTag } from "../components/composites/GradeTag";
import { UsersRound } from "lucide-react";

export interface RosterPageProps {
  roster: RosterCharacter[];
  trainingCharacterId: string | null;
  onOpenCharacter: (characterId: string) => void;
}

/** 角色墙：当前角色摘要 + CharacterCard 网格。 */
export const RosterPage: React.FC<RosterPageProps> = ({
  roster,
  trainingCharacterId,
  onOpenCharacter,
}) => {
  if (roster.length === 0) {
    return (
      <div className="page-placeholder">
        <EmptyState
          icon={UsersRound}
          title="还没有角色档案"
          description="完成库街区同步后，角色墙会显示全部角色卡片、共鸣链、武器谐振与 5 件声骸总分。"
        />
      </div>
    );
  }

  const sorted = [...roster].sort(compareByPersonalPower);
  const current =
    sorted.find((character) => character.characterId === trainingCharacterId) ??
    sorted[0];

  return (
    <div className="roster-page">
      <section className="roster-summary" aria-label="当前培养角色摘要">
        <span className="roster-summary__label">当前培养角色</span>
        <Avatar src={current.avatarUrl} name={current.name} size="lg" />
        <span className="roster-summary__identity">
          <Tooltip label={current.name} whenTruncated block>
            <span className="roster-summary__name truncate" data-truncate="true">
              {current.name}
            </span>
          </Tooltip>
          <span className="roster-summary__meta">
            <ElementBadge
              element={current.element}
              iconUrl={current.elementIconUrl}
            />
            <span aria-hidden="true">·</span>
            <Num value={current.sequence} /> 链
            <span aria-hidden="true">·</span>
            <Tooltip label={current.weaponName} whenTruncated>
              <span className="truncate" data-truncate="true">
                {current.weaponName} 精炼 <Num value={current.weaponRank} />
              </span>
            </Tooltip>
          </span>
        </span>
        <span className="roster-summary__score">
          <span className="roster-summary__score-label">
            <Num value={current.slots.length} /> / 5 件总分
          </span>
          <Num value={formatScore(current.totalScore)} />
          <GradeTag grade={current.avgGrade} />
        </span>
        <Button
          variant="primary"
          icon={ArrowRight}
          onClick={() => onOpenCharacter(current.characterId)}
        >
          进入战力计算
        </Button>
      </section>

      <NodeDivider />

      <div className="roster-grid-head">
        <span>
          全部角色 <strong><Num value={roster.length} /></strong> 名
        </span>
        <span>点击卡片进入角色战力计算</span>
      </div>

      <div className="roster-grid">
        {sorted.map((character) => (
          <CharacterCard
            key={character.characterId}
            character={character}
            current={character.characterId === current.characterId}
            onOpen={() => onOpenCharacter(character.characterId)}
          />
        ))}
      </div>
    </div>
  );
};
