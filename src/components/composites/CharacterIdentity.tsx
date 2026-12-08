import React from "react";
import type { RosterCharacter } from "../../types";
import { ElementBadge } from "../primitives/ElementBadge";
import { Num } from "../primitives/Num";
import { Tooltip } from "../primitives/Tooltip";

export interface CharacterIdentityProps {
  character: RosterCharacter;
  className?: string;
}

/** 角色身份：名称 + 元素 + 共鸣链 + 武器摘要。 */
export const CharacterIdentity: React.FC<CharacterIdentityProps> = ({
  character,
  className,
}) => {
  const weapon = `武器 ${character.weaponName} · 精炼 ${character.weaponRank}`;

  return (
    <div className={["char-identity", className ?? ""].filter(Boolean).join(" ")}>
      <h2 className="char-identity__heading">
        <Tooltip label={character.name} whenTruncated block>
          <span
            className="char-identity__name truncate"
            data-truncate="true"
          >
            {character.name}
          </span>
        </Tooltip>
      </h2>
      <span className="char-identity__meta">
        <ElementBadge
          element={character.element}
          iconUrl={character.elementIconUrl}
        />
        <span className="char-identity__sep" aria-hidden="true" />
        <span><Num value={character.sequence} /> 链</span>
        <span className="char-identity__sep" aria-hidden="true" />
        <Tooltip label={weapon} whenTruncated>
          <span
            className="char-identity__weapon truncate"
            data-truncate="true"
          >
            {weapon}
          </span>
        </Tooltip>
      </span>
    </div>
  );
};
