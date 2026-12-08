import React from "react";
import {
  ArrowRight,
  CircleCheck,
  History,
  RefreshCw,
  TriangleAlert,
  UsersRound,
} from "lucide-react";
import {
  compareByPersonalPower,
  formatPower,
  formatRelativeTime,
  formatScore,
  type OverviewData,
  type RosterCharacter,
} from "../types";
import { Button } from "../components/primitives/Button";
import { Icon } from "../components/primitives/Icon";
import { Avatar } from "../components/primitives/Avatar";
import { Num } from "../components/primitives/Num";
import { CharacterIdentity } from "../components/composites/CharacterIdentity";
import { EmptyState } from "../components/composites/EmptyState";
import { Portrait } from "../components/composites/Portrait";
import { RankRow } from "../components/composites/RankRow";
import { ScoreArc } from "../components/composites/ScoreArc";
import { StatTile } from "../components/composites/StatTile";
import { Leaderboard } from "../components/patterns/Leaderboard";

export interface OverviewPageProps {
  data: OverviewData;
  trainingCharacterId: string | null;
  onSelectCharacter: (characterId: string) => void;
  onSync: () => void;
  onOpenHistory: () => void;
  onOpenStopLoss: () => void;
}

interface Advice {
  verdict: string;
  tone: "focus" | "warning" | "danger";
  detail: string;
}

function buildAdvice(character: RosterCharacter): Advice {
  const baseDetail = `个人战力 ${formatPower(character)} · 有效词条 ${character.effectiveRolls} 条`;

  if (character.critRatePct > 100) {
    return {
      verdict: "暴击溢出",
      tone: "warning",
      detail: `暴击率 ${character.critRatePct.toFixed(1)}% 已超出上限，请替换溢出词条 · ${baseDetail}`,
    };
  }

  if (character.erPct < character.targetErPct && character.totalScore >= 75) {
    return {
      verdict: "补足共鸣效率",
      tone: "warning",
      detail: `共鸣效率低于目标 ${character.targetErPct}%，优先补足循环 · ${baseDetail}`,
    };
  }

  if (character.totalScore >= 85) {
    return { verdict: "建议保留", tone: "focus", detail: baseDetail };
  }

  if (character.totalScore >= 75) {
    return { verdict: "继续强化", tone: "focus", detail: baseDetail };
  }

  return {
    verdict: "建议止损",
    tone: "danger",
    detail: `5 件总分 ${formatScore(character.totalScore)}，低于保留线 · ${baseDetail}`,
  };
}

/** 总览：主角色聚焦 + 侧栏榜单 + 同步元信息。 */
export const OverviewPage: React.FC<OverviewPageProps> = ({
  data,
  trainingCharacterId,
  onSelectCharacter,
  onSync,
  onOpenHistory,
  onOpenStopLoss,
}) => {
  const { roster, backpack, shell, equippedCount, pendingCount } = data;

  if (roster.length === 0) {
    return (
      <div className="page-placeholder">
        <EmptyState
          icon={UsersRound}
          title="还没有角色档案"
          description="本地档案为空。完成库街区同步或等待游戏内识别后，这里会显示培养角色的练度结论、最强角色与最强声骸。"
          actions={
            <>
              <Button variant="primary" icon={RefreshCw} onClick={onSync}>
                重新同步
              </Button>
              <Button variant="ghost" icon={History} onClick={onOpenHistory}>
                查看历史消息
              </Button>
            </>
          }
        />
      </div>
    );
  }

  const rankedCharacters = [...roster].sort(compareByPersonalPower).slice(0, 5);
  const rankedEchoes = [...backpack]
    .sort((a, b) => b.score - a.score)
    .slice(0, 5);

  const training =
    roster.find((character) => character.characterId === trainingCharacterId) ??
    [...roster].sort(compareByPersonalPower)[0];

  const advice = buildAdvice(training);
  const lastSync = formatRelativeTime(shell.kuroLastSyncAt);

  return (
    <div className="overview">
      <section className="overview__focus" aria-label="培养角色聚焦">
        <div className="overview__who">
          <CharacterIdentity character={training} />
        </div>

        <div className="overview__stage">
          <Portrait src={training.portraitUrl} name={training.name} />

          <div className="overview__read">
            <ScoreArc
              score={training.totalScore}
              grade={training.avgGrade}
              label="5 件总分"
            />

            <p
              className={[
                "overview__verdict",
                advice.tone === "warning" ? "overview__verdict--warning" : "",
                advice.tone === "danger" ? "overview__verdict--danger" : "",
              ]
                .filter(Boolean)
                .join(" ")}
            >
              <strong>{advice.verdict}</strong>
              <span>{advice.detail}</span>
            </p>

            <div className="overview__stats">
              <StatTile
                label="暴击率"
                value={training.critRatePct}
                digits={1}
                suffix="%"
                ratio={training.critRatePct / 100}
              />
              <StatTile
                label="暴击伤害"
                value={training.critDmgPct}
                digits={0}
                suffix="%"
                ratio={training.critDmgPct / 300}
              />
              <StatTile
                label="共鸣效率"
                hint={`目标 ${training.targetErPct}%`}
                value={training.erPct}
                digits={0}
                suffix="%"
                ratio={training.erPct / 200}
                markerRatio={training.targetErPct / 200}
                tone={training.erPct >= training.targetErPct ? "success" : "warning"}
              />
            </div>
          </div>
        </div>
      </section>

      <aside className="overview__side" aria-label="榜单与同步信息">
        <Leaderboard
          title="最强角色 TOP 5"
          note="按个人战力"
          emptyLabel="暂无角色数据"
        >
          {rankedCharacters.map((character, index) => (
            <RankRow
              key={character.characterId}
              rank={index + 1}
              name={character.name}
              meta={`${character.sequence} 链`}
              value={formatPower(character)}
              grade={character.avgGrade}
              leading={
                <Avatar
                  src={character.avatarUrl}
                  name={character.name}
                  size="md"
                />
              }
              current={character.characterId === training.characterId}
              onSelect={() => onSelectCharacter(character.characterId)}
              selectLabel={`将 ${character.name} 设为培养角色`}
            />
          ))}
        </Leaderboard>

        <Leaderboard
          title="最强声骸 TOP 5"
          note="按声骸总体评分"
          emptyLabel="暂无声骸数据"
        >
          {rankedEchoes.map((echo, index) => (
            <RankRow
              key={`${echo.index}-${echo.echoName}`}
              rank={index + 1}
              name={echo.echoName}
              meta={`${echo.cost}-COST`}
              value={formatScore(echo.score)}
              grade={echo.grade}
              leading={
                <Avatar
                  src={echo.echoIconUrl}
                  name={echo.echoName}
                  size="md"
                />
              }
            />
          ))}
        </Leaderboard>

        <div className="overview__meta">
          <p className="overview__meta-line">
            <span className="overview__meta-group">
              <span>上次库街区同步</span>
              <b>{lastSync}</b>
            </span>
            <span className="overview__meta-group">
              <span className="overview__meta-sep" aria-hidden="true">·</span>
              <b><Num value={roster.length} /></b>
              <span>名角色</span>
            </span>
            <span className="overview__meta-group">
              <span className="overview__meta-sep" aria-hidden="true">·</span>
              <b><Num value={equippedCount} /></b>
              <span>件装备声骸</span>
            </span>
            <span className="overview__meta-group">
              <span className="overview__meta-sep" aria-hidden="true">·</span>
              <span>背包声骸</span>
              <b><Num value={backpack.length} /></b>
              <span>件</span>
            </span>
          </p>

          <div className="overview__todo">
            {pendingCount > 0 ? (
              <span className="overview__todo-text">
                <span className="overview__todo-icon">
                  <Icon as={TriangleAlert} size="sm" />
                </span>
                <span>{pendingCount} 件未满级声骸待判断</span>
              </span>
            ) : (
              <span className="overview__todo-text overview__todo-text--clear">
                <span className="overview__todo-icon">
                  <Icon as={CircleCheck} size="sm" />
                </span>
                <span>暂无未满级声骸</span>
              </span>
            )}
            <Button
              variant={pendingCount > 0 ? "primary" : "secondary"}
              size="sm"
              icon={ArrowRight}
              onClick={onOpenStopLoss}
            >
              查看止损建议
            </Button>
          </div>
        </div>
      </aside>
    </div>
  );
};
