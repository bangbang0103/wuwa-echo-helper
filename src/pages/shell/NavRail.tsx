import React from "react";
import { Backpack, History, LayoutGrid, Swords, UsersRound } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { Icon } from "../../components/primitives/Icon";
import { Tooltip } from "../../components/primitives/Tooltip";

export type PageId = "overview" | "roster" | "teams" | "backpack" | "history";

export interface NavItem {
  id: PageId;
  label: string;
  icon: LucideIcon;
}

export const NAV_ITEMS: NavItem[] = [
  { id: "overview", label: "总览", icon: LayoutGrid },
  { id: "roster", label: "角色墙", icon: UsersRound },
  { id: "teams", label: "配队战力", icon: Swords },
  { id: "backpack", label: "声骸背包", icon: Backpack },
  { id: "history", label: "历史消息", icon: History },
];

export interface NavRailProps {
  active: PageId;
  onNavigate: (page: PageId) => void;
  disabled?: boolean;
}

/** 约 64px 图标导航：当前项由荧黄图标、短竖线与轻微底色共同表达。 */
export const NavRail: React.FC<NavRailProps> = ({
  active,
  onNavigate,
  disabled = false,
}) => (
  <nav className="nav-rail" aria-label="主导航">
    {NAV_ITEMS.map((item) => (
      <Tooltip key={item.id} label={item.label} placement="right">
        <button
          type="button"
          className="nav-rail__item"
          aria-label={item.label}
          aria-current={!disabled && active === item.id ? "page" : undefined}
          aria-disabled={disabled || undefined}
          disabled={disabled}
          onClick={() => {
            if (!disabled) onNavigate(item.id);
          }}
        >
          <Icon as={item.icon} size="md" />
        </button>
      </Tooltip>
    ))}
  </nav>
);
