import React from "react";
import { Pencil, Trash2 } from "lucide-react";
import {
  averageEchoScore,
  estimateCycleDamage,
  formatScore,
  gradeForAverageScore,
  type TeamMember,
  type TeamPreset,
} from "../../types";
import { Avatar } from "../primitives/Avatar";
import { Button } from "../primitives/Button";
import { ElementBadge } from "../primitives/ElementBadge";
import { Num } from "../primitives/Num";
import { Tooltip } from "../primitives/Tooltip";
import { GradeTag } from "./GradeTag";

export interface TeamCardProps {
  team: TeamPreset;
  onEdit?: () => void;
  onDelete?: () => void;
}

function memberGrade(member: TeamMember): string | null {
  const average = averageEchoScore(member.echoes);
  return average === null ? null : gradeForAverageScore(average);
}

/** 配队卡片：3 名成员 + 声骸均分 / 评级 + 归一化 DPR / DPS。 */
export const TeamCard: React.FC<TeamCardProps> = ({
  team,
  onEdit,
  onDelete,
}) => {
  const allEchoes = team.members.flatMap((member) => member.echoes);
  const average = averageEchoScore(allEchoes);
  const grade =
    team.grade ||
    (average === null ? "" : gradeForAverageScore(average));
  const cycles = team.members
    .map((member) => (member.panel ? estimateCycleDamage(member.panel) : null))
    .filter((cycle): cycle is { dpr: number; dps: number } => Boolean(cycle));
  const dpr = cycles.reduce((sum, cycle) => sum + cycle.dpr, 0);
  const dps = cycles.reduce((sum, cycle) => sum + cycle.dps, 0);

  return (
    <section className="team-card" aria-label={`${team.name} 配队`}>
      <header className="team-card__head">
        <span className="team-card__title">
          <Tooltip label={team.name} whenTruncated block>
            <span className="team-card__name" data-truncate="true">
              {team.name}
            </span>
          </Tooltip>
          <span className="team-card__badge">
            {team.isTemplate ? "推荐模板" : "我的配队"}
          </span>
        </span>
        <span className="team-card__power">
          <span className="team-card__power-label">团队总战力</span>
          <Num value={team.teamCombatPower.toLocaleString("zh-CN")} />
        </span>
      </header>

      <div className="team-card__members">
        {team.members.map((member) => {
          const memberAverage = averageEchoScore(member.echoes);
          const memberGradeLabel = memberGrade(member);
          return (
            <div className="team-member" key={member.characterId}>
              <Avatar src={member.avatarUrl} name={member.name} size="lg" />
              <div className="team-member__body">
                <span className="team-member__name">
                  <Tooltip label={member.name} whenTruncated block>
                    <span className="truncate" data-truncate="true">
                      {member.name}
                    </span>
                  </Tooltip>
                </span>
                <span className="team-member__meta">
                  <ElementBadge
                    element={member.element}
                    iconUrl={member.elementIconUrl}
                  />
                  <span aria-hidden="true">·</span>
                  <Num value={member.sequence} /> 链
                </span>
                <Tooltip
                  label={`${member.weaponName} · 精炼 ${member.weaponRank}`}
                  whenTruncated
                  block
                >
                  <span className="team-member__weapon" data-truncate="true">
                    {member.weaponName} · 精炼 <Num value={member.weaponRank} />
                  </span>
                </Tooltip>
              </div>
              <div className="team-member__score">
                <span className="team-member__score-label">5 件均分</span>
                <Num
                  value={
                    memberAverage === null ? "—" : formatScore(memberAverage)
                  }
                />
                {memberGradeLabel ? (
                  <GradeTag grade={memberGradeLabel} />
                ) : null}
                {!member.panel ? (
                  <span className="team-member__missing">面板缺失</span>
                ) : null}
              </div>
            </div>
          );
        })}
      </div>

      <div className="team-card__metrics">
        <span className="team-card__metric">
          <span>声骸均分</span>
          <b className="num">{average === null ? "—" : formatScore(average)}</b>
        </span>
        <span className="team-card__metric">
          <span>综合评级</span>
          {average === null && !grade ? (
            <span>—</span>
          ) : (
            <GradeTag grade={grade} />
          )}
        </span>
        <span className="team-card__metric">
          <span>整队循环 DPR</span>
          <b className="num">{dpr ? dpr.toLocaleString("zh-CN") : "—"}</b>
        </span>
        <span className="team-card__metric">
          <span>整队 DPS</span>
          <b className="num">{dps ? dps.toLocaleString("zh-CN") : "—"}</b>
        </span>
      </div>

      <p className="team-card__note">
        循环伤害为前端归一化估算（12 段 × 100% 攻击 / 24 秒），仅用于横向比较。
      </p>

      {!team.isTemplate ? (
        <div className="team-card__actions">
          <Button
            variant="secondary"
            size="sm"
            icon={Pencil}
            onClick={onEdit}
          >
            调整成员
          </Button>
          <Button
            variant="danger"
            size="sm"
            icon={Trash2}
            onClick={onDelete}
          >
            删除配队
          </Button>
        </div>
      ) : null}
    </section>
  );
};
