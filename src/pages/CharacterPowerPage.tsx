import React, { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  Backpack,
  CircleCheck,
  Download,
  TriangleAlert,
  X,
} from "lucide-react";
import { api, isTauriEnvironment } from "../api";
import type {
  BackpackEcho,
  EchoSlotItem,
  RosterCharacter,
} from "../types";
import { estimateCycleDamage, formatScore } from "../types";
import { Avatar } from "../components/primitives/Avatar";
import { Button } from "../components/primitives/Button";
import { ElementBadge } from "../components/primitives/ElementBadge";
import { FlowDivider } from "../components/primitives/FlowDivider";
import { Icon } from "../components/primitives/Icon";
import { NodeDivider } from "../components/primitives/NodeDivider";
import { Num } from "../components/primitives/Num";
import { Tooltip } from "../components/primitives/Tooltip";
import { BuffCheckRow } from "../components/composites/BuffCheckRow";
import { GradeTag } from "../components/composites/GradeTag";
import { MainStatRow, type MainStatTone } from "../components/composites/MainStatRow";
import { Portrait } from "../components/composites/Portrait";
import { SlotRing } from "../components/composites/SlotRing";
import { SubstatRow } from "../components/composites/SubstatRow";
import { CollapsibleSection } from "../components/patterns/CollapsibleSection";
import { HoverPreview } from "../components/patterns/HoverPreview";
import { UnderlineTabs } from "../components/patterns/UnderlineTabs";

export interface CharacterPowerPageProps {
  character: RosterCharacter;
  backpack: BackpackEcho[];
}

interface BuffRowModel {
  id: string;
  label: string;
  detail: string;
  valuePct: number;
}

const SLOT_COUNT = 5;

function parseBuffRows(tags: string[]): BuffRowModel[] {
  return tags.map((tag, index) => {
    const parts = tag.split("·");
    const label = (parts.shift() ?? tag).trim() || `Buff ${index + 1}`;
    const detail = parts.join("·").trim();
    const match = tag.match(/([\d.]+)\s*%/);
    return {
      id: `buff-${index}`,
      label,
      detail: detail || tag,
      valuePct: match ? Number.parseFloat(match[1]) : 0,
    };
  });
}


function mainStatStatus(
  mainStatText: string,
  element: string
): { tone: MainStatTone; text: string } {
  const text = mainStatText.trim();
  if (!text) return { tone: "unknown", text: "主词条未知" };
  const fitting = ["暴击", "攻击", "共鸣效率", `${element}伤害`];
  if (fitting.some((hint) => text.includes(hint))) {
    return { tone: "valid", text: "主词条契合" };
  }
  if (/生命|防御/.test(text)) {
    return { tone: "caution", text: "需按角色定位判断" };
  }
  return { tone: "unknown", text: "主词条已记录" };
}

function slotLevel(
  character: RosterCharacter,
  slot: EchoSlotItem,
  backpack: BackpackEcho[]
): number | null {
  const equipped = backpack.find(
    (echo) =>
      echo.equippedBy === character.characterId && echo.echoName === slot.echoName
  );
  const fallback = equipped ?? backpack.find((echo) => echo.echoName === slot.echoName);
  return typeof fallback?.level === "number" ? fallback.level : null;
}

const formatNumber = (value: number) => value.toLocaleString("zh-CN");

export const CharacterPowerPage: React.FC<CharacterPowerPageProps> = ({
  character,
  backpack,
}) => {
  const [selectedSlotIndex, setSelectedSlotIndex] = useState(
    character.slots[0]?.slotIndex ?? 1
  );
  const [disabledBuffs, setDisabledBuffs] = useState<Record<string, boolean>>({});
  const [buffRevision, setBuffRevision] = useState(0);
  const [exportOpen, setExportOpen] = useState(false);

  const slotMap = useMemo(() => {
    const map = new Map<number, EchoSlotItem>();
    character.slots.forEach((slot) => map.set(slot.slotIndex, slot));
    return map;
  }, [character.slots]);

  const selectedSlot = slotMap.get(selectedSlotIndex) ?? null;
  const buffs = useMemo(
    () => parseBuffRows(character.selfBuffTags),
    [character.selfBuffTags]
  );
  const enabledBuffs = buffs.filter((buff) => !disabledBuffs[buff.id]);
  const activeBuffPct = enabledBuffs.reduce(
    (total, buff) => total + buff.valuePct,
    0
  );
  const panel = character.combatPanel;
  const baseCycle = panel ? estimateCycleDamage(panel) : null;
  const cycle = baseCycle
    ? {
        dpr: Math.round(baseCycle.dpr * (1 + activeBuffPct / 100)),
        dps: Math.round(baseCycle.dps * (1 + activeBuffPct / 100)),
      }
    : null;
  const selectedLevel = selectedSlot
    ? slotLevel(character, selectedSlot, backpack)
    : null;
  const mainStatus = selectedSlot
    ? mainStatStatus(selectedSlot.mainStatText, character.element)
    : null;
  const slotFlowToken = `${character.characterId}-${selectedSlotIndex}`;
  const buffFlowToken = `${activeBuffPct}-${buffRevision}`;

  useEffect(() => {
    setSelectedSlotIndex(character.slots[0]?.slotIndex ?? 1);
    setDisabledBuffs({});
    setBuffRevision((value) => value + 1);
  }, [character.characterId]);

  useEffect(() => {
    if (
      !character.slots.some((slot) => slot.slotIndex === selectedSlotIndex)
    ) {
      setSelectedSlotIndex(character.slots[0]?.slotIndex ?? 1);
    }
  }, [character.slots, selectedSlotIndex]);

  const toggleBuff = (id: string, checked: boolean) => {
    setDisabledBuffs((previous) => ({ ...previous, [id]: !checked }));
    setBuffRevision((value) => value + 1);
  };

  const resetBuffs = () => {
    setDisabledBuffs({});
    setBuffRevision((value) => value + 1);
  };

  const alerts: Array<{ tone: "warning" | "success"; text: string }> = [];
  if (!panel) {
    alerts.push({
      tone: "warning",
      text: "实战面板缺失，无法判断暴击溢出与共鸣效率；请完成同步后刷新。",
    });
  } else {
    if (panel.critRatePct > 100) {
      alerts.push({
        tone: "warning",
        text: `暴击率 ${panel.critRatePct.toFixed(1)}% 已溢出 ${(
          panel.critRatePct - 100
        ).toFixed(1)}%，请替换溢出词条。`,
      });
    }
    if (panel.erPct < character.targetErPct) {
      alerts.push({
        tone: "warning",
        text: `共鸣效率 ${panel.erPct.toFixed(0)}% 未达目标 ${character.targetErPct}%，需要补足循环。`,
      });
    }
    if (alerts.length === 0) {
      alerts.push({ tone: "success", text: "暴击无溢出 · 共鸣效率已达标。" });
    }
  }

  const statRows: Array<[string, string]> = panel
    ? [
        ["生命", formatNumber(Math.round(panel.hp))],
        ["攻击", formatNumber(Math.round(panel.atk))],
        ["防御", formatNumber(Math.round(panel.def))],
        ["暴击率", `${panel.critRatePct.toFixed(1)}%`],
        ["暴击伤害", `${panel.critDmgPct.toFixed(0)}%`],
        [`共鸣效率 · 目标 ${character.targetErPct}%`, `${panel.erPct.toFixed(0)}%`],
        ["属性伤害加成", `${panel.elementDmgBonusPct.toFixed(1)}%`],
      ]
    : [
        ["生命", "—"],
        ["攻击", "—"],
        ["防御", "—"],
        ["暴击率", "—"],
        ["暴击伤害", "—"],
        [`共鸣效率 · 目标 ${character.targetErPct}%`, "—"],
        ["属性伤害加成", "—"],
      ];

  return (
    <div className="power-page">
      <section className="power-summary" aria-label="角色摘要">
        <Avatar src={character.avatarUrl} name={character.name} size="lg" />
        <span className="power-summary__identity">
          <Tooltip label={character.name} whenTruncated block>
            <span className="power-summary__name truncate" data-truncate="true">
              {character.name}
            </span>
          </Tooltip>
          <span className="power-summary__meta">
            <ElementBadge element={character.element} iconUrl={character.elementIconUrl} />
            <span aria-hidden="true">·</span>
            <Num value={character.sequence} /> 链
            <span aria-hidden="true">·</span>
            <Tooltip
              label={`${character.weaponName} · 精炼 ${character.weaponRank}`}
              whenTruncated
            >
              <span className="power-summary__weapon truncate" data-truncate="true">
                {character.weaponName} · 精炼 <Num value={character.weaponRank} />
              </span>
            </Tooltip>
          </span>
        </span>
        <span className="power-summary__score">
          <span className="power-summary__score-label">
            <Num value={character.slots.length} /> / 5 件总分
          </span>
          <Num value={formatScore(character.totalScore)} />
          <GradeTag grade={character.avgGrade} />
        </span>
        <Button variant="primary" icon={Download} onClick={() => setExportOpen(true)}>
          导出练度卡片预览
        </Button>
      </section>

      <NodeDivider />

      <div className="power-grid">
        <aside className="power-slots" aria-label="五件声骸槽位">
          {Array.from({ length: SLOT_COUNT }, (_, index) => {
            const slotIndex = index + 1;
            const slot = slotMap.get(slotIndex) ?? null;
            const level = slot ? slotLevel(character, slot, backpack) : null;
            const active = slot !== null && selectedSlotIndex === slotIndex;

            return (
              <button
                key={slotIndex}
                type="button"
                className="slot-item"
                data-active={active ? "true" : undefined}
                disabled={!slot}
                aria-label={
                  slot
                    ? `查看 ${slot.echoName} 的词条拆解`
                    : `空槽位 ${slotIndex}`
                }
                aria-pressed={active}
                onClick={() => {
                  if (slot) setSelectedSlotIndex(slotIndex);
                }}
              >
                <SlotRing
                  active={active}
                  empty={!slot}
                  cost={slot?.cost}
                  level={level}
                  equipped={Boolean(slot)}
                  echoName={slot?.echoName}
                  echoIconUrl={slot?.echoIconUrl}
                />
                <span className="slot-item__meta">
                  <Tooltip label={slot?.echoName ?? "空槽位"} whenTruncated block>
                    <span
                      className="slot-item__name truncate"
                      data-truncate="true"
                    >
                      {slot?.echoName ?? "空槽位"}
                    </span>
                  </Tooltip>
                  <span className="slot-item__sub">
                    {slot
                      ? `${slot.cost}-COST${
                          level === null ? "" : ` · +${level}`
                        }`
                      : `空槽位 ${slotIndex}`}
                  </span>
                </span>
                <span className="slot-item__score">
                  {slot ? (
                    <>
                      <Num value={formatScore(slot.score)} />
                      <GradeTag grade={slot.grade} />
                    </>
                  ) : (
                    "—"
                  )}
                </span>
              </button>
            );
          })}
        </aside>

        <section className="power-detail" aria-label="选中声骸拆解">
          {selectedSlot && mainStatus ? (
            <>
              <div className="power-detail__head">
                <span className="power-detail__title">
                  <h3>
                    {selectedSlot.echoName} · {selectedSlot.cost}-COST
                  </h3>
                  <span className="power-detail__sub">
                    {selectedSlot.sonataSet || "套装未知"} ·{" "}
                    {selectedLevel === null ? "等级未知" : `+${selectedLevel}`} ·
                    已装备于 {character.name}
                  </span>
                </span>
                <span className="power-detail__score">
                  <Num value={formatScore(selectedSlot.score)} />
                  <GradeTag grade={selectedSlot.grade} />
                </span>
              </div>

              <MainStatRow
                mainStatText={selectedSlot.mainStatText}
                tone={mainStatus.tone}
                statusText={mainStatus.text}
              />

              <FlowDivider token={slotFlowToken} />

              <div className="power-section-label">
                <span>副词条拆解</span>
                <span>
                  {selectedSlot.substats.length} / 5 条
                  {selectedSlot.substats.length < 5
                    ? " · 不足 5 条按实际排布"
                    : ""}
                </span>
              </div>

              {selectedSlot.substats.length > 0 ? (
                <div role="table" aria-label="副词条档位与得分">
                  <div className="substat-header" role="row">
                    <span role="columnheader">词条</span>
                    <span role="columnheader">数值</span>
                    <span role="columnheader">档位轨</span>
                    <span role="columnheader">档位</span>
                    <span role="columnheader">得分</span>
                  </div>
                  {selectedSlot.substats.map((substat, index) => (
                    <SubstatRow
                      key={`${substat.label}-${index}`}
                      substat={substat}
                    />
                  ))}
                </div>
              ) : (
                <p className="substat-empty">
                  该声骸尚未解锁副词条，词条拆解将在识别到数据后显示。
                </p>
              )}
            </>
          ) : (
            <div className="power-detail__empty">
              <Icon as={Backpack} size="lg" />
              <p>左侧没有可拆解的声骸。选择已有槽位查看主副词条与档位得分。</p>
            </div>
          )}
        </section>

        <aside className="power-panel" aria-label="实战面板与循环估算">
          <div className="power-section-label">
            <span>实战面板</span>
            <span>{panel ? "已计算" : "数据缺失"}</span>
          </div>

          <div className="power-stats">
            {statRows.map(([label, value]) => (
              <div className="power-stats__row" key={label}>
                <span>{label}</span>
                <b>
                  <Num value={value} />
                </b>
              </div>
            ))}
          </div>

          <div className="power-alerts">
            {alerts.map((alert) => (
              <div
                key={alert.text}
                className={[
                  "power-alert",
                  alert.tone === "warning" ? "power-alert--warning" : "",
                  alert.tone === "success" ? "power-alert--success" : "",
                ]
                  .filter(Boolean)
                  .join(" ")}
              >
                <span className="power-alert__icon">
                  <Icon
                    as={alert.tone === "warning" ? TriangleAlert : CircleCheck}
                    size="sm"
                  />
                </span>
                <span>{alert.text}</span>
              </div>
            ))}
          </div>

          <FlowDivider token={buffFlowToken} />

          <div className="power-cycle">
            <span className="power-cycle__item">
              单轮循环总伤 DPR
              <Num
                value={cycle ? formatNumber(cycle.dpr) : "—"}
                className="power-cycle__value"
              />
            </span>
            <span className="power-cycle__item">
              秒伤 DPS
              <Num
                value={cycle ? formatNumber(cycle.dps) : "—"}
                className="power-cycle__value"
              />
            </span>
          </div>
          <p className="power-cycle__note">
            按 12 段 × 100% 攻击 / 24 秒归一化估算，
            仅用于本地横向比较；Buff 勾选会实时重算。
          </p>

          <CollapsibleSection
            title="实战 Buff"
            meta={`${enabledBuffs.length}/${buffs.length} 项 · 归一化 +${activeBuffPct.toFixed(0)}%`}
          >
            {buffs.length > 0 ? (
              <div className="buff-list">
                {buffs.map((buff) => (
                  <HoverPreview
                    key={buff.id}
                    onReset={resetBuffs}
                    preview={
                      <>
                        <div className="hover-preview__title">{buff.label}</div>
                        <div className="hover-preview__row">
                          <span>来源</span>
                          <span>{buff.detail}</span>
                        </div>
                        <div className="hover-preview__row">
                          <span>归一化加成</span>
                          <span>+{buff.valuePct.toFixed(0)}%</span>
                        </div>
                      </>
                    }
                  >
                    <BuffCheckRow
                      id={buff.id}
                      label={buff.label}
                      detail={buff.detail}
                      valuePct={buff.valuePct}
                      checked={!disabledBuffs[buff.id]}
                      onChange={(checked) => toggleBuff(buff.id, checked)}
                    />
                  </HoverPreview>
                ))}
              </div>
            ) : (
              <p className="substat-empty">
                当前档案没有记录额外 Buff；同步后可在 HUD 与配队页继续补充。
              </p>
            )}
          </CollapsibleSection>
        </aside>
      </div>

      {exportOpen ? (
        <ExportPreviewDialog
          character={character}
          backpack={backpack}
          onClose={() => setExportOpen(false)}
        />
      ) : null}
    </div>
  );
};

interface ExportPreviewDialogProps {
  character: RosterCharacter;
  backpack: BackpackEcho[];
  onClose: () => void;
}

const EXPORT_TABS = [
  { id: "preview", label: "卡片预览" },
  { id: "settings", label: "导出设置" },
];

const ExportPreviewDialog: React.FC<ExportPreviewDialogProps> = ({
  character,
  backpack,
  onClose,
} ) => {
  const [tab, setTab] = useState("preview");
  const [exporting, setExporting] = useState(false);
  const [result, setResult] = useState<{ ok: boolean; text: string } | null>(
    null
  );
  const dialogRef = useRef<HTMLDivElement>(null);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  useEffect(() => {
    const previousFocus = document.activeElement as HTMLElement | null;
    const timer = window.requestAnimationFrame(() => dialogRef.current?.focus());
    const handleKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        onCloseRef.current();
        return;
      }
      if (event.key !== "Tab") return;

      const dialog = dialogRef.current;
      if (!dialog) return;
      const focusable = Array.from(
        dialog.querySelectorAll<HTMLElement>(
          "button:not(:disabled), input:not(:disabled), [href], [tabindex]:not([tabindex='-1'])"
        )
      );
      if (focusable.length === 0) return;
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      if (event.shiftKey && (document.activeElement === first || document.activeElement === dialog)) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };
    document.addEventListener("keydown", handleKey);
    return () => {
      window.cancelAnimationFrame(timer);
      document.removeEventListener("keydown", handleKey);
      previousFocus?.focus();
    };
  }, []);

  const handleExport = async () => {
    if (exporting) return;
    setExporting(true);
    setResult(null);
    try {
      if (!isTauriEnvironment()) {
        setResult({
          ok: false,
          text: "预览模式：导出未连接 Tauri，未生成文件。",
        });
        return;
      }
      const path = await api.exportCharacterCard(character.characterId);
      setResult({ ok: true, text: `已导出：${path}` });
    } catch (error) {
      setResult({
        ok: false,
        text: `导出失败：${error instanceof Error ? error.message : String(error)}`,
      });
    } finally {
      setExporting(false);
    }
  };

  const panelId = "export-panel";
  const previewSlots = Array.from({ length: SLOT_COUNT }, (_, index) => {
    const slot = character.slots.find((item) => item.slotIndex === index + 1);
    return slot ?? null;
  });

  return createPortal(
    <div
      className="export-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div
        ref={dialogRef}
        className="export-dialog"
        role="dialog"
        aria-modal="true"
        aria-label="导出练度卡片预览"
        tabIndex={-1}
      >
        <div className="export-dialog__head">
          <span className="export-dialog__title">导出练度卡片</span>
          <Button
            variant="ghost"
            icon={X}
            iconOnly
            ariaLabel="关闭导出预览"
            onClick={onClose}
          />
        </div>

        <UnderlineTabs
          items={EXPORT_TABS}
          value={tab}
          onChange={setTab}
          panelId={panelId}
          ariaLabel="导出分区"
        />

        <div
          id={panelId}
          role="tabpanel"
          aria-labelledby={`${panelId}-tab-${tab}`}
        >
          {tab === "preview" ? (
            <div className="export-preview">
              <div className="export-preview__canvas">
                <div className="export-card">
                  <Portrait
                    src={character.portraitUrl}
                    name={character.name}
                  />
                  <div className="export-card__main">
                    <span className="export-card__name">{character.name}</span>
                    <span className="export-card__meta">
                      <ElementBadge
                        element={character.element}
                        iconUrl={character.elementIconUrl}
                      />
                      <span aria-hidden="true">·</span>
                      <Num value={character.sequence} /> 链
                      <span aria-hidden="true">·</span>
                      {character.weaponName} · 精炼 <Num value={character.weaponRank} />
                    </span>
                    <span className="export-card__score">
                      <Num value={formatScore(character.totalScore)} />
                      <GradeTag grade={character.avgGrade} />
                    </span>
                    <span className="export-card__meta">
                      {character.slots.length} / 5 件总分 · 本地档案
                    </span>
                    <div className="export-card__stats">
                      <div className="power-stats__row">
                        <span>暴击率</span>
                        <b>
                          <Num
                            value={
                              character.combatPanel
                                ? `${character.combatPanel.critRatePct.toFixed(1)}%`
                                : "—"
                            }
                          />
                        </b>
                      </div>
                      <div className="power-stats__row">
                        <span>暴击伤害</span>
                        <b>
                          <Num
                            value={
                              character.combatPanel
                                ? `${character.combatPanel.critDmgPct.toFixed(0)}%`
                                : "—"
                            }
                          />
                        </b>
                      </div>
                      <div className="power-stats__row">
                        <span>共鸣效率</span>
                        <b>
                          <Num
                            value={
                              character.combatPanel
                                ? `${character.combatPanel.erPct.toFixed(0)}%`
                                : "—"
                            }
                          />
                        </b>
                      </div>
                    </div>
                  </div>
                  <div className="export-card__slot-list">
                    {previewSlots.map((slot, index) => (
                      <div className="export-card__slot" key={index}>
                        <span className="export-card__slot-name">
                          {slot
                            ? `${slot.echoName} · ${slot.cost}-COST · ${
                                slotLevel(character, slot, backpack) === null
                                  ? "等级未知"
                                  : `+${slotLevel(character, slot, backpack)}`
                              }`
                            : `空槽位 ${index + 1}`}
                        </span>
                        <span>
                          {slot ? (
                            <>
                              <Num value={formatScore(slot.score)} />{" "}
                              <GradeTag grade={slot.grade} />
                            </>
                          ) : (
                            "—"
                          )}
                        </span>
                      </div>
                    ))}
                  </div>
                  <div className="export-card__footer">
                    <span>鸣潮声骸助手 · 本地档案</span>
                    <span>1280 × 760</span>
                  </div>
                </div>
              </div>
            </div>
          ) : (
            <div className="export-settings">
              <div className="export-settings__row">
                <span>输出格式</span>
                <b>PNG 长图</b>
              </div>
              <div className="export-settings__row">
                <span>预览比例</span>
                <b>1280 × 760</b>
              </div>
              <div className="export-settings__row">
                <span>渲染方式</span>
                <b>Rust 离线渲染</b>
              </div>
              <div className="export-settings__row">
                <span>包含内容</span>
                <b>角色摘要 / 5 件拆解 / 面板</b>
              </div>
            </div>
          )}
        </div>

        <div className="export-dialog__foot">
          <p className="export-dialog__note">
            预览与 Rust 渲染可能存在字体级差异；最终以导出 PNG 为准。
          </p>
          <Button
            variant="primary"
            icon={Download}
            onClick={() => void handleExport()}
            disabled={exporting}
          >
            {exporting ? "正在导出…" : "导出 PNG"}
          </Button>
        </div>
        {result ? (
          <p
            className={[
              "export-dialog__result",
              result.ok ? "" : "export-dialog__result--error",
            ]
              .filter(Boolean)
              .join(" ")}
            role="status"
          >
            {result.text}
          </p>
        ) : null}
      </div>
    </div>,
    document.body
  );
};
