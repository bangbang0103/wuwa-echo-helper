import React, { useEffect, useMemo, useState } from "react";
import { Backpack, Search, Trash2 } from "lucide-react";
import {
  formatScore,
  type BackpackEcho,
  type EchoSlotItem,
  type OverviewData,
  type RosterCharacter,
} from "../types";
import { Avatar } from "../components/primitives/Avatar";
import { Button } from "../components/primitives/Button";
import { GradeTag } from "../components/composites/GradeTag";
import { Num } from "../components/primitives/Num";
import { EmptyState } from "../components/composites/EmptyState";
import { EchoRow } from "../components/composites/EchoRow";
import { DeltaValue } from "../components/composites/DeltaValue";
import { BatchActionBar } from "../components/patterns/BatchActionBar";
import { ConfirmDialog } from "../components/patterns/ConfirmDialog";

export interface BackpackPageProps {
  data: OverviewData;
  trainingCharacterId: string | null;
  onSync: () => void;
  onOpenHistory: () => void;
}

const PAGE_SIZE = 8;
const UNDO_WINDOW_MS = 7 * 24 * 60 * 60 * 1000;

type EquipFilter = "unequipped" | "all" | "equipped";

function currentSlot(
  roster: RosterCharacter[],
  trainingCharacterId: string | null,
  cost: number
): { character: RosterCharacter; slot: EchoSlotItem } | null {
  const character =
    roster.find((item) => item.characterId === trainingCharacterId) ??
    roster[0];
  if (!character) return null;
  const slot = character.slots.find((item) => item.cost === cost);
  return slot ? { character, slot } : null;
}

/** 声骸背包：筛选、分页、同 Cost 替换对比与无效清理。 */
export const BackpackPage: React.FC<BackpackPageProps> = ({
  data,
  trainingCharacterId,
  onSync,
  onOpenHistory,
}) => {
  const [setFilter, setSetFilter] = useState("all");
  const [costFilter, setCostFilter] = useState("all");
  const [scoreFilter, setScoreFilter] = useState("all");
  const [equipFilter, setEquipFilter] = useState<EquipFilter>("unequipped");
  const [page, setPage] = useState(0);
  const [selectedIndex, setSelectedIndex] = useState<number | null>(null);
  const [cleaned, setCleaned] = useState<BackpackEcho[]>([]);
  const [lastCleanup, setLastCleanup] = useState<{
    items: BackpackEcho[];
    at: number;
  } | null>(null);
  const [confirmCleanup, setConfirmCleanup] = useState(false);

  const syncKey = data.syncLogs.kuroLastSyncAt ?? "";
  useEffect(() => {
    // TODO(backend): 清理记录与 7 天撤销窗口需要 SQLite 持久化；当前随同步时间重置。
    setCleaned([]);
    setLastCleanup(null);
  }, [syncKey]);

  useEffect(() => {
    setPage(0);
  }, [setFilter, costFilter, scoreFilter, equipFilter]);

  const sets = useMemo(
    () =>
      [...new Set(data.backpack.map((echo) => echo.sonataSet).filter(Boolean))].sort(
        (a, b) => a.localeCompare(b, "zh-CN")
      ),
    [data.backpack]
  );

  const cleanedIds = useMemo(
    () => new Set(cleaned.map((echo) => echo.index)),
    [cleaned]
  );

  const filtered = useMemo(() => {
    return data.backpack
      .filter((echo) => !cleanedIds.has(echo.index))
      .filter((echo) => {
        if (setFilter !== "all" && echo.sonataSet !== setFilter) return false;
        if (costFilter !== "all" && echo.cost !== Number(costFilter)) return false;
        if (scoreFilter === "85" && echo.score < 85) return false;
        if (scoreFilter === "75" && echo.score < 75) return false;
        if (scoreFilter === "60" && echo.score < 60) return false;
        if (scoreFilter === "low" && echo.score >= 60) return false;
        if (equipFilter === "unequipped" && echo.equippedBy !== null) return false;
        if (equipFilter === "equipped" && echo.equippedBy === null) return false;
        return true;
      })
      .sort((a, b) => b.score - a.score);
  }, [cleanedIds, costFilter, data.backpack, equipFilter, scoreFilter, setFilter]);

  const pageCount = Math.max(1, Math.ceil(filtered.length / PAGE_SIZE));

  useEffect(() => {
    setPage((value) => Math.min(value, pageCount - 1));
  }, [pageCount]);

  const safePage = Math.min(page, pageCount - 1);
  const pageItems = filtered.slice(
    safePage * PAGE_SIZE,
    safePage * PAGE_SIZE + PAGE_SIZE
  );
  const activeEcho =
    filtered.find((echo) => echo.index === selectedIndex) ?? filtered[0] ?? null;

  const comparison = activeEcho
    ? currentSlot(data.roster, trainingCharacterId, activeEcho.cost)
    : null;
  // TODO(backend): favorite / cacheState / expired 当前来自可选前端字段，需后端补齐。
  // TODO(backend): “对所有角色都不适配”的权威判定需后端提供，当前仅做前端启发式。
  const invalidCandidates = useMemo(
    () =>
      data.backpack.filter(
        (echo) =>
          !cleanedIds.has(echo.index) &&
          echo.equippedBy === null &&
          (echo.score < 60 ||
            echo.cacheState === "expired" ||
            echo.level === 0)
      ),
    [cleanedIds, data.backpack]
  );
  const undoAvailable =
    lastCleanup !== null &&
    Date.now() - lastCleanup.at < UNDO_WINDOW_MS &&
    cleaned.length > 0;

  const resetFilters = () => {
    setSetFilter("all");
    setCostFilter("all");
    setScoreFilter("all");
    setEquipFilter("all");
  };

  const executeCleanup = () => {
    const items = invalidCandidates;
    if (items.length === 0) return;
    // TODO(backend): 由后端提供“对所有角色都不适配”的权威判定并持久化清理结果。
    setCleaned((previous) => [...previous, ...items]);
    setLastCleanup({ items, at: Date.now() });
    setSelectedIndex(null);
  };

  const undoCleanup = () => {
    if (!lastCleanup) return;
    const undoIds = new Set(lastCleanup.items.map((echo) => echo.index));
    setCleaned((previous) => previous.filter((echo) => !undoIds.has(echo.index)));
    setLastCleanup(null);
  };

  if (data.backpack.length === 0) {
    return (
      <div className="page-placeholder">
        <EmptyState
          icon={Backpack}
          title="背包里还没有声骸"
          description="完成库街区同步或等待视觉识别入库后，这里会显示未装备声骸、筛选与替换对比。"
          actions={
            <>
              <Button variant="primary" onClick={onSync}>
                重新同步
              </Button>
              <Button variant="ghost" onClick={onOpenHistory}>
                查看历史消息
              </Button>
            </>
          }
        />
      </div>
    );
  }

  return (
    <div className="backpack-page">
      <section className="backpack-filters" aria-label="声骸筛选">
        <label className="field field--inline">
          <span>套装</span>
          <select
            className="field__input"
            value={setFilter}
            onChange={(event) => setSetFilter(event.target.value)}
          >
            <option value="all">全部套装</option>
            {sets.map((set) => (
              <option key={set} value={set}>
                {set}
              </option>
            ))}
          </select>
        </label>
        <label className="field field--inline">
          <span>Cost</span>
          <select
            className="field__input"
            value={costFilter}
            onChange={(event) => setCostFilter(event.target.value)}
          >
            <option value="all">全部 Cost</option>
            <option value="4">4-COST</option>
            <option value="3">3-COST</option>
            <option value="1">1-COST</option>
          </select>
        </label>
        <label className="field field--inline">
          <span>评分</span>
          <select
            className="field__input"
            value={scoreFilter}
            onChange={(event) => setScoreFilter(event.target.value)}
          >
            <option value="all">全部评分</option>
            <option value="85">≥ 85</option>
            <option value="75">≥ 75</option>
            <option value="60">≥ 60</option>
            <option value="low">&lt; 60</option>
          </select>
        </label>
        <label className="field field--inline">
          <span>状态</span>
          <select
            className="field__input"
            value={equipFilter}
            onChange={(event) => setEquipFilter(event.target.value as EquipFilter)}
          >
            <option value="unequipped">未装备</option>
            <option value="equipped">已装备</option>
            <option value="all">全部</option>
          </select>
        </label>
        <span className="backpack-filters__count">
          <Num value={filtered.length} /> / <Num value={data.backpack.length} /> 件
        </span>
      </section>

      {undoAvailable ? (
        <BatchActionBar
          count={lastCleanup?.items.length ?? cleaned.length}
          note="撤销记录保留 7 天或至下次库街区同步"
          onUndo={undoCleanup}
        />
      ) : null}

      <div className="backpack-layout">
        <section className="echo-list-panel" aria-label="声骸列表">
          <div className="echo-list__head">
            <h2>声骸列表</h2>
            <span>按评分降序 · 每页 {PAGE_SIZE} 件</span>
          </div>

          {pageItems.length > 0 ? (
            <>
              <div className="echo-table-head">
                <span>声骸</span>
                <span>Cost</span>
                <span>主词条</span>
                <span>评分</span>
                <span>评级</span>
                <span>状态</span>
              </div>
              <div className="echo-rows" aria-label="未装备声骸">
                {pageItems.map((echo) => (
                  <EchoRow
                    key={echo.index}
                    echo={echo}
                    selected={activeEcho?.index === echo.index}
                    onSelect={() => setSelectedIndex(echo.index)}
                  />
                ))}
              </div>
            </>
          ) : (
            <EmptyState
              icon={Search}
              title="没有匹配的声骸"
              description="当前筛选条件下没有结果。可以调整套装、Cost、评分或装备状态。"
              actions={
                <Button variant="secondary" onClick={resetFilters}>
                  清除筛选
                </Button>
              }
            />
          )}

          {filtered.length > PAGE_SIZE ? (
            <div className="pager">
              <Button
                variant="ghost"
                size="sm"
                disabled={safePage <= 0}
                onClick={() => setPage((value) => Math.max(0, value - 1))}
              >
                上一页
              </Button>
              <span className="pager__status num">
                第 {safePage + 1} / {pageCount} 页
              </span>
              <Button
                variant="ghost"
                size="sm"
                disabled={safePage >= pageCount - 1}
                onClick={() => setPage((value) => Math.min(pageCount - 1, value + 1))}
              >
                下一页
              </Button>
            </div>
          ) : null}

          {cleaned.length > 0 ? (
            <section className="cleaned-group" aria-label="已清理声骸">
              <div className="echo-list__head">
                <h2>已清理</h2>
                <span>{cleaned.length} 件 · 可撤销或至下次同步</span>
              </div>
              <div className="echo-rows" aria-label="已清理声骸">
                {cleaned.map((echo) => (
                  <EchoRow key={`cleaned-${echo.index}`} echo={echo} cleaned />
                ))}
              </div>
            </section>
          ) : null}
        </section>

        <aside className="echo-detail-panel" aria-label="声骸详情与对比">
          {activeEcho ? (
            <EchoCompare
              echo={activeEcho}
              current={comparison}
              trainingName={
                (comparison?.character ?? data.roster[0])?.name ?? "当前角色"
              }
            />
          ) : (
            <EmptyState
              icon={Backpack}
              title="选择一件声骸"
              description="从左侧列表选择声骸，查看主词条、评分与同 Cost 槽位的替换收益。"
            />
          )}
          <section className="clean-panel" aria-label="无效声骸清理">
            <div className="clean-panel__head">
              <h2>无效声骸清理</h2>
              <span>{invalidCandidates.length} 件候选</span>
            </div>
            <p>
              当前按「未装备 + 评分 &lt; 60 / 等级 0 / 已过期」推断；
              所有角色适配判定与清理持久化待后端支持。
            </p>
            <Button
              variant="danger"
              icon={Trash2}
              disabled={invalidCandidates.length === 0}
              onClick={() => setConfirmCleanup(true)}
            >
              一键清理无效声骸
            </Button>
          </section>
        </aside>
      </div>

      {confirmCleanup ? (
        <ConfirmDialog
          title="清理所有角色都不适配的声骸？"
          description={`将把 ${invalidCandidates.length} 件声骸移入「已清理」分组，可在 7 天内撤销。当前判定为前端启发式，实际持久化待后端支持。`}
          items={invalidCandidates.map((echo) => `${echo.echoName} · ${echo.sonataSet}`)}
          confirmLabel="执行清理"
          onConfirm={executeCleanup}
          onClose={() => setConfirmCleanup(false)}
        />
      ) : null}
    </div>
  );
};

interface EchoCompareProps {
  echo: BackpackEcho;
  current: { character: RosterCharacter; slot: EchoSlotItem } | null;
  trainingName: string;
}

const EchoCompare: React.FC<EchoCompareProps> = ({
  echo,
  current,
  trainingName,
}) => {
  const delta = current ? echo.score - current.slot.score : echo.score;
  const sameEcho = current?.slot.echoName === echo.echoName;

  return (
    <section className="echo-compare" aria-label="同 Cost 替换对比">
      <div className="echo-compare__head">
        <div>
          <h2>替换对比</h2>
          <p>
            对照 {trainingName} 的 {echo.cost}-COST 槽位
          </p>
        </div>
        <GradeTag grade={echo.grade} />
      </div>
      <div className="echo-compare__grid">
        <div className="compare-card">
          <span className="compare-card__label">当前装备</span>
          {current ? (
            <>
              <span className="compare-card__identity">
                <Avatar
                  src={current.slot.echoIconUrl}
                  name={current.slot.echoName}
                  size="md"
                />
                <span className="compare-card__name">{current.slot.echoName}</span>
              </span>
              <span className="compare-card__main">
                {current.slot.mainStatText}
              </span>
              <span className="compare-card__score">
                <Num value={formatScore(current.slot.score)} />
                <GradeTag grade={current.slot.grade} />
              </span>
            </>
          ) : (
            <span className="compare-card__empty">
              该 Cost 槽位为空，可直接替换
            </span>
          )}
        </div>
        <div className="compare-card compare-card--candidate">
          <span className="compare-card__label">候选声骸</span>
          <span className="compare-card__identity">
            <Avatar src={echo.echoIconUrl} name={echo.echoName} size="md" />
            <span className="compare-card__name">{echo.echoName}</span>
          </span>
          <span className="compare-card__main">{echo.mainStatText}</span>
          <span className="compare-card__score">
            <Num value={formatScore(echo.score)} />
            <GradeTag grade={echo.grade} />
          </span>
        </div>
      </div>
      <div className="echo-compare__delta">
        <DeltaValue delta={delta} suffix=" 分" label="替换收益" />
        <span>
          {sameEcho
            ? "该槽位当前即此声骸"
            : current
              ? `当前槽位 ${current.slot.sonataSet || "套装未知"}`
              : "无同 Cost 装备可比较"}
        </span>
      </div>
      <p className="echo-compare__note">
        {echo.equippedBy
          ? `该声骸已装备于 ${echo.equippedName ?? "其他角色"}。`
          : "该声骸当前未装备。"}{" "}
        {/* TODO(backend): 提供跨角色适配与替换收益的权威计算。 */}
      </p>
    </section>
  );
};
