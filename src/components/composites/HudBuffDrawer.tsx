import React from "react";
import type { HudBuffGroup, HudBuffItem } from "../../types";
import { BuffCheckRow } from "./BuffCheckRow";
import { CollapsibleSection } from "../patterns/CollapsibleSection";

export interface HudBuffDrawerProps {
  items: HudBuffItem[];
  enabled: Record<string, boolean>;
  onToggle: (id: string, checked: boolean) => void;
  buffDelta: number;
}

const GROUP_LABEL: Record<HudBuffGroup, string> = {
  weight: "权重来源",
  sequence: "共鸣链",
  weapon: "武器",
  sonata: "套装",
  teammate: "队友",
  teammateWeapon: "队友武器",
};

const GROUP_ORDER: HudBuffGroup[] = [
  "weight",
  "sequence",
  "weapon",
  "sonata",
  "teammate",
  "teammateWeapon",
];

/** HUD 折叠 Buff 栏：默认关闭，勾选后由父级实时计算试算分。 */
export const HudBuffDrawer: React.FC<HudBuffDrawerProps> = ({
  items,
  enabled,
  onToggle,
  buffDelta,
}) => {
  const activeCount = items.filter((item) => enabled[item.id] !== false).length;

  return (
    <CollapsibleSection
      title="实战 Buff"
      meta={
        items.length > 0
          ? `${activeCount}/${items.length} 项 · 试算 ${
              buffDelta >= 0 ? "+" : ""
            }${buffDelta.toFixed(1)} 分`
          : "待接入"
      }
      className="hud-buff-drawer"
    >
      {items.length > 0 ? (
        <div className="hud-buff-list">
          {GROUP_ORDER.map((group) => {
            const groupItems = items.filter((item) => item.group === group);
            if (groupItems.length === 0) return null;
            return (
              <div className="hud-buff-group" key={group}>
                <span className="hud-buff-group__label">
                  {GROUP_LABEL[group]}
                </span>
                {groupItems.map((item) => (
                  <BuffCheckRow
                    key={item.id}
                    id={item.id}
                    label={item.label}
                    detail={item.detail}
                    valuePct={item.valuePct}
                    checked={enabled[item.id] !== false}
                    onChange={(checked) => onToggle(item.id, checked)}
                  />
                ))}
              </div>
            );
          })}
        </div>
      ) : (
        <p className="hud-empty">
          Buff 明细待后端补齐；暂时只展示当前评分与词条。
          {/* TODO(backend): 输出权重来源、共鸣链、武器、套装、队友与队友武器加成项。 */}
        </p>
      )}
    </CollapsibleSection>
  );
};
