import React from "react";
import { formatScore, type RosterCharacter } from "../../types";
import { Avatar } from "../primitives/Avatar";
import { ElementBadge } from "../primitives/ElementBadge";
import { Node } from "../primitives/Node";
import { Num } from "../primitives/Num";
import { Tooltip } from "../primitives/Tooltip";
import { SequenceMeter } from "./SequenceMeter";
import { ResonanceMeter } from "./ResonanceMeter";
import { GradeTag } from "./GradeTag";

export interface CharacterCardProps {
  character: RosterCharacter;
  current?: boolean;
  onOpen: () => void;
}

/** 角色墙卡片：头像、链、谐振、5 件总分与评级。 */
export const CharacterCard: React.FC<CharacterCardProps> = ({
  character,
  current = false,
  onOpen,
}) => (
  <button
    type="button"
    className={[
      "character-card",
      current ? "character-card--current" : "",
    ]
      .filter(Boolean)
      .join(" ")}
    onClick={onOpen}
    aria-label={`打开 ${character.name} 的角色战力计算`}
    aria-current={current ? "true" : undefined}
  >
    <span className="character-card__head">
      <Avatar src={character.avatarUrl} name={character.name} size="lg" />
      <span className="character-card__identity">
        <Tooltip label={character.name} whenTruncated block>
          <span
            className="character-card__name truncate"
            data-truncate="true"
          >
            {character.name}
          </span>
        </Tooltip>
        <span className="character-card__meta">
          <ElementBadge
            element={character.element}
            iconUrl={character.elementIconUrl}
          />
          <span aria-hidden="true">·</span>
          <Tooltip label={character.weaponName} whenTruncated>
            <span
              className="character-card__weapon truncate"
              data-truncate="true"
            >
              {character.weaponName}
            </span>
          </Tooltip>
        </span>
      </span>
    </span>

    <span className="character-card__meters">
      <span className="character-card__meter">
        <span className="character-card__meter-label">链</span>
        <SequenceMeter sequence={character.sequence} />
      </span>
      <span className="character-card__meter">
        <span className="character-card__meter-label">谐振</span>
        <ResonanceMeter rank={character.weaponRank} />
      </span>
    </span>

    <span className="character-card__score">
      <span className="character-card__score-label">
        <Num value={`${character.slots.length}/5`} /> 件总分
      </span>
      <span className="character-card__score-main">
        <Num value={formatScore(character.totalScore)} />
        <GradeTag grade={character.avgGrade} />
        {current ? (
          <span className="character-card__current">
            <Node state="active" />
            培养中
          </span>
        ) : null}
      </span>
    </span>
  </button>
);
