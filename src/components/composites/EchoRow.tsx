import React from "react";
import {
  Check,
  Clock3,
  Database,
  Star,
  Trash2,
} from "lucide-react";
import type { BackpackEcho } from "../../types";
import { formatScore } from "../../types";
import { Avatar } from "../primitives/Avatar";
import { Icon } from "../primitives/Icon";
import { Num } from "../primitives/Num";
import { Tooltip } from "../primitives/Tooltip";
import { GradeTag } from "./GradeTag";

export interface EchoRowProps {
  echo: BackpackEcho;
  selected?: boolean;
  cleaned?: boolean;
  onSelect?: () => void;
}

interface EchoStatus {
  text: string;
  tone: "equipped" | "favorite" | "cached" | "expired" | "cleaned";
  title: string;
  icon: typeof Check;
}

function statusesFor(echo: BackpackEcho, cleaned: boolean): EchoStatus[] {
  const statuses: EchoStatus[] = [];
  if (cleaned) {
    statuses.push({ text: "已清理", tone: "cleaned", title: "本轮已清理", icon: Trash2 });
  } else if (echo.equippedBy) {
    statuses.push({
      text: "已装备",
      tone: "equipped",
      title: echo.equippedName ? `已装备于 ${echo.equippedName}` : "已装备",
      icon: Check,
    });
  }
  if (!cleaned && echo.favorite) {
    statuses.push({ text: "收藏", tone: "favorite", title: "已收藏", icon: Star });
  }
  if (!cleaned && echo.cacheState === "cached") {
    statuses.push({ text: "缓存", tone: "cached", title: "已缓存", icon: Database });
  }
  if (!cleaned && echo.cacheState === "expired") {
    statuses.push({ text: "过期", tone: "expired", title: "识别结果已过期", icon: Clock3 });
  }
  if (!cleaned && !echo.equippedBy && !echo.favorite && !echo.cacheState) {
    statuses.push({ text: "未装备", tone: "cached", title: "未装备", icon: Database });
  }
  return statuses;
}

/** 声骸条目：列表与网格共享同一信息结构。 */
export const EchoRow: React.FC<EchoRowProps> = ({
  echo,
  selected = false,
  cleaned = false,
  onSelect,
}) => {
  const interactive = Boolean(onSelect) && !cleaned;
  const statuses = statusesFor(echo, cleaned);

  return (
    <button
      type="button"
      className={[
        "echo-row",
        selected ? "echo-row--selected" : "",
        cleaned ? "echo-row--cleaned" : "",
      ]
        .filter(Boolean)
        .join(" ")}
      data-active={selected ? "true" : undefined}
      disabled={!interactive}
      aria-pressed={interactive ? selected : undefined}
      aria-label={`${echo.echoName}，${echo.cost}-COST，评分 ${formatScore(
        echo.score
      )}，${statuses.map((status) => status.text).join("，")}`}
      onClick={onSelect}
    >
      <span className="echo-row__identity">
        <Avatar src={echo.echoIconUrl} name={echo.echoName} size="md" />
        <span className="echo-row__text">
          <Tooltip label={echo.echoName} whenTruncated block>
            <span className="echo-row__name truncate" data-truncate="true">
              {echo.echoName}
            </span>
          </Tooltip>
          <span className="echo-row__set truncate">{echo.sonataSet || "套装未知"}</span>
        </span>
      </span>
      <span className="echo-row__cost num">{echo.cost}C</span>
      <Tooltip label={echo.mainStatText || "主词条未知"} whenTruncated block>
        <span className="echo-row__main truncate" data-truncate="true">
          {echo.mainStatText || "主词条未知"}
        </span>
      </Tooltip>
      <Num value={formatScore(echo.score)} className="echo-row__score" />
      <span className="echo-row__grade">
        <GradeTag grade={echo.grade} />
      </span>
      <span className="echo-row__statuses">
        {statuses.map((status) => (
          <span
            key={status.text}
            className={`echo-status echo-status--${status.tone}`}
            title={status.title}
          >
            <Icon as={status.icon} size="sm" />
            {status.text}
          </span>
        ))}
      </span>
    </button>
  );
};
