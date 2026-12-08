import React, { useEffect, useMemo, useState } from "react";
import { Plus, Swords, X } from "lucide-react";
import {
  compareByPersonalPower,
  averageEchoScore,
  gradeForAverageScore,
  type RosterCharacter,
  type TeamMember,
  type TeamPreset,
} from "../types";
import { Button } from "../components/primitives/Button";
import { EmptyState } from "../components/composites/EmptyState";
import { NodeDivider } from "../components/primitives/NodeDivider";
import { TeamCard } from "../components/composites/TeamCard";
import { ConfirmDialog } from "../components/patterns/ConfirmDialog";

export interface TeamsPageProps {
  teams: TeamPreset[];
  roster: RosterCharacter[];
}

interface EditorState {
  mode: "create" | "edit";
  id?: string;
  name: string;
  memberIds: string[];
}

function defaultMemberIds(roster: RosterCharacter[]): string[] {
  const ids = [...roster]
    .sort(compareByPersonalPower)
    .slice(0, 3)
    .map((character) => character.characterId);
  while (ids.length < 3) ids.push("");
  return ids;
}

function teamMember(character: RosterCharacter): TeamMember {
  return {
    characterId: character.characterId,
    name: character.name,
    element: character.element,
    elementIconUrl: character.elementIconUrl,
    avatarUrl: character.avatarUrl,
    sequence: character.sequence,
    weaponName: character.weaponName,
    weaponRank: character.weaponRank,
    panel: character.combatPanel,
    echoes: character.slots,
  };
}

function buildTeam(
  previous: TeamPreset | undefined,
  name: string,
  members: RosterCharacter[],
  index: number
): TeamPreset {
  const teamMembers = members.map(teamMember);
  const scores = teamMembers.flatMap((member) =>
    member.echoes.map((echo) => echo.score)
  );
  const average = averageEchoScore(scores.map((score) => ({ score })));
  const grade = average === null ? "B" : gradeForAverageScore(average);
  return {
    index,
    id: previous?.id ?? `local-team-${Date.now()}`,
    name,
    isTemplate: false,
    teamCombatPower: Math.round(
      teamMembers.reduce(
        (sum, member) => sum + (member.panel?.combatPower ?? 0),
        0
      )
    ),
    grade,
    members: teamMembers,
    teamBuffs: previous?.teamBuffs ?? [],
  };
}

/** 配队战力：推荐模板自动匹配 + 本地自定义配队编辑。 */
export const TeamsPage: React.FC<TeamsPageProps> = ({ teams, roster }) => {
  // TODO(backend): 配队编辑/删除命令尚未提供；本页维护本地草稿。
  const [localTeams, setLocalTeams] = useState<TeamPreset[]>(teams);
  const [editor, setEditor] = useState<EditorState | null>(null);
  const [editorError, setEditorError] = useState<string | null>(null);
  const [deleting, setDeleting] = useState<TeamPreset | null>(null);

  useEffect(() => {
    setLocalTeams(teams);
  }, [teams]);

  const sortedRoster = useMemo(
    () => [...roster].sort(compareByPersonalPower),
    [roster]
  );
  const ownedIds = useMemo(
    () => new Set(roster.map((character) => character.characterId)),
    [roster]
  );
  // TODO(backend): 推荐模板库与角色匹配应由 Rust 静态配置输出；当前读取 get_teams_data。
  const recommended = localTeams.filter(
    (team) =>
      team.isTemplate &&
      team.members.length > 0 &&
      team.members.every((member) => ownedIds.has(member.characterId))
  );
  const custom = localTeams.filter((team) => !team.isTemplate);

  const openCreate = () => {
    setEditorError(null);
    setEditor({
      mode: "create",
      name: `自定义配队 ${custom.length + 1}`,
      memberIds: defaultMemberIds(roster),
    });
  };

  const openEdit = (team: TeamPreset) => {
    setEditorError(null);
    setEditor({
      mode: "edit",
      id: team.id,
      name: team.name,
      memberIds: Array.from(
        { length: 3 },
        (_, index) => team.members[index]?.characterId ?? ""
      ),
    });
  };

  const saveEditor = () => {
    if (!editor) return;
    const name = editor.name.trim();
    const ids = editor.memberIds.map((id) => id.trim());
    if (!name) {
      setEditorError("请填写配队名称。");
      return;
    }
    if (new Set(ids).size !== 3 || ids.some((id) => !id)) {
      setEditorError("请选择 3 名不同角色。");
      return;
    }
    const members = ids
      .map((id) => roster.find((character) => character.characterId === id))
      .filter((character): character is RosterCharacter => Boolean(character));
    if (members.length !== 3) {
      setEditorError("角色档案不完整，无法保存该配队。");
      return;
    }
    // TODO(backend): 配队新建/调整/删除写入独立命令；当前仅维护本地草稿。
    if (editor.mode === "create") {
      setLocalTeams((previous) => [
        ...previous,
        buildTeam(undefined, name, members, previous.length),
      ]);
    } else {
      setLocalTeams((previous) =>
        previous.map((team) =>
          team.id === editor.id
            ? buildTeam(team, name, members, team.index)
            : team
        )
      );
    }
    setEditor(null);
  };

  const confirmDelete = () => {
    if (!deleting) return;
    // TODO(backend): 删除配队持久化；模板不可删除，仅自定义配队展示删除入口。
    setLocalTeams((previous) =>
      previous.filter((team) => team.id !== deleting.id)
    );
    setDeleting(null);
  };

  if (localTeams.length === 0 && !editor) {
    return (
      <div className="page-placeholder">
        <EmptyState
          icon={Swords}
          title="暂无配队"
          description="同步角色档案后，推荐模板会自动匹配已拥有角色；也可以手动新建 3 人配队。"
          actions={
            <Button
              variant="primary"
              icon={Plus}
              onClick={openCreate}
              disabled={roster.length < 3}
            >
              新建配队
            </Button>
          }
        />
      </div>
    );
  }

  const selectedIds = editor?.memberIds ?? [];

  return (
    <div className="teams-page">
      <section className="teams-section" aria-label="推荐配队">
        <div className="teams-section__head">
          <div>
            <h2>推荐配队</h2>
            <p>按静态模板自动匹配当前已拥有角色。</p>
          </div>
          <span className="teams-section__count">
            {recommended.length} 套可用模板
          </span>
        </div>
        {recommended.length > 0 ? (
          <div className="teams-grid">
            {recommended.map((team) => (
              <TeamCard key={team.id} team={team} />
            ))}
          </div>
        ) : (
          <p className="teams-empty-note">
            当前已拥有角色不足以匹配推荐模板。
            {/* TODO(backend): 推荐模板库缺失时由后端提供静态模板与匹配结果。 */}
          </p>
        )}
      </section>

      <NodeDivider />

      <section className="teams-section" aria-label="我的配队">
        <div className="teams-section__head">
          <div>
            <h2>我的配队</h2>
            <p>本地草稿先在本页生效；写入档案需要后续后端命令。</p>
          </div>
          <Button
            variant="secondary"
            icon={Plus}
            onClick={openCreate}
            disabled={roster.length < 3 || editor !== null}
          >
            新建配队
          </Button>
        </div>

        {editor ? (
          <div className="team-editor" role="group" aria-label="配队编辑">
            <div className="team-editor__head">
              <h3>{editor.mode === "create" ? "新建配队" : "调整配队成员"}</h3>
              <Button
                variant="ghost"
                icon={X}
                iconOnly
                ariaLabel="关闭配队编辑"
                onClick={() => setEditor(null)}
              />
            </div>
            <div className="team-editor__fields">
              <label className="field">
                <span>配队名称</span>
                <input
                  className="field__input"
                  value={editor.name}
                  onChange={(event) =>
                    setEditor((previous) =>
                      previous
                        ? { ...previous, name: event.target.value }
                        : previous
                    )
                  }
                  placeholder="输入配队名称"
                />
              </label>
              {[0, 1, 2].map((index) => (
                <label className="field" key={index}>
                  <span>成员 {index + 1}</span>
                  <select
                    className="field__input"
                    value={editor.memberIds[index] ?? ""}
                    onChange={(event) =>
                      setEditor((previous) => {
                        if (!previous) return previous;
                        const memberIds = [...previous.memberIds];
                        memberIds[index] = event.target.value;
                        return { ...previous, memberIds };
                      })
                    }
                  >
                    <option value="">选择角色</option>
                    {sortedRoster.map((character) => (
                      <option
                        key={character.characterId}
                        value={character.characterId}
                        disabled={selectedIds.some(
                          (id, selectedIndex) =>
                            selectedIndex !== index &&
                            id === character.characterId
                        )}
                      >
                        {character.name} · {character.sequence} 链
                      </option>
                    ))}
                  </select>
                </label>
              ))}
            </div>
            {editorError ? (
              <p className="team-editor__error" role="alert">
                {editorError}
              </p>
            ) : null}
            <div className="team-editor__actions">
              <Button variant="ghost" onClick={() => setEditor(null)}>
                取消
              </Button>
              <Button variant="primary" onClick={saveEditor}>
                保存配队
              </Button>
            </div>
            <p className="team-editor__note">
              本地编辑暂不写入数据库；重新打开页面后会恢复当前档案。
            </p>
          </div>
        ) : null}

        {custom.length > 0 ? (
          <div className="teams-grid">
            {custom.map((team) => (
              <TeamCard
                key={team.id}
                team={team}
                onEdit={() => openEdit(team)}
                onDelete={() => setDeleting(team)}
              />
            ))}
          </div>
        ) : (
          <p className="teams-empty-note">
            还没有自定义配队。推荐模板可直接用于查看，也可以新建自己的 3 人组合。
          </p>
        )}
      </section>

      {deleting ? (
        <ConfirmDialog
          title="删除这套配队？"
          description={`将删除「${deleting.name}」。删除后无法从本页恢复，且当前后端尚未提供撤销命令。`}
          confirmLabel="删除配队"
          onConfirm={confirmDelete}
          onClose={() => setDeleting(null)}
        />
      ) : null}
    </div>
  );
};
