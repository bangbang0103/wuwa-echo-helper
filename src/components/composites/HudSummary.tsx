import React from "react";
import {
  CircleCheck,
  Info,
  TriangleAlert,
} from "lucide-react";
import type { HudState } from "../../types";
import { Avatar } from "../primitives/Avatar";
import { ElementBadge } from "../primitives/ElementBadge";
import { GradeTag } from "./GradeTag";
import { Icon } from "../primitives/Icon";
import { Num } from "../primitives/Num";
import { Tooltip } from "../primitives/Tooltip";

export interface HudSummaryProps {
  hud: HudState;
  buffDelta: number;
}

function adviceTone(advice: string | null): "success" | "warning" {
  return advice && /止损|溢出|未达标|异常|失败/.test(advice)
    ? "warning"
    : "success";
}

/** 第一眼摘要：分数、评级、主词条合法性、双暴概率与建议。 */
export const HudSummary: React.FC<HudSummaryProps> = ({ hud, buffDelta }) => {
  const tone = adviceTone(hud.advice);
  const adjusted = hud.hasScore
    ? Number.parseFloat(hud.scoreText) + buffDelta
    : null;

  return (
    <section className="hud-summary" aria-label="评分摘要">
      <header className="hud-summary__head">
        <span className="hud-summary__echo">
          <Avatar src={hud.echoIconUrl} name={hud.echoName} size="lg" />
          <span className="hud-summary__echo-text">
            <Tooltip label={hud.echoName} whenTruncated block>
              <strong className="truncate" data-truncate="true">
                {hud.echoName}
              </strong>
            </Tooltip>
            <span className="hud-summary__meta">
              <span>{hud.costLv}</span>
              <span aria-hidden="true">·</span>
              <ElementBadge
                element={hud.element}
                iconUrl={hud.elementIconUrl}
              />
              <span>{hud.characterName}</span>
              <span aria-hidden="true">·</span>
              <span>{hud.sequence} 链</span>
              {hud.sonataSet ? (
                <>
                  <span aria-hidden="true">·</span>
                  <span>{hud.sonataSet}</span>
                </>
              ) : null}
            </span>
          </span>
        </span>
        <span className="hud-summary__score">
          <Num value={hud.hasScore ? hud.scoreText : "—"} />
          {hud.grade ? <GradeTag grade={hud.grade} /> : null}
          {adjusted !== null && Math.abs(buffDelta) > 0.05 ? (
            <small className="hud-summary__adjusted">
              试算 <Num value={adjusted.toFixed(1)} />
            </small>
          ) : null}
        </span>
      </header>

      <div className="hud-summary__facts">
        <span className="hud-fact">
          <span className="hud-fact__label">主词条</span>
          <b>{hud.mainStatText || "未知"}</b>
          <span
            className={`hud-fact__status hud-fact__status--${
              hud.mainStatValid ? "good" : "danger"
            }`}
          >
            <Icon as={hud.mainStatValid ? CircleCheck : TriangleAlert} size="sm" />
            {hud.mainStatValid ? "契合" : "偏离"}
          </span>
        </span>
        <span className="hud-fact">
          <span className="hud-fact__label">未满级</span>
          <b>
            {typeof hud.unmaxedSockets === "number"
              ? `${hud.unmaxedSockets} 孔`
              : "待识别"}
          </b>
          <span className="hud-fact__status">
            <Icon as={Info} size="sm" />
            出双暴{" "}
            {typeof hud.doubleCritChancePct === "number"
              ? `${hud.doubleCritChancePct.toFixed(1)}%`
              : "—"}
          </span>
        </span>
      </div>

      <p className={`hud-advice hud-advice--${tone}`}>
        <Icon as={tone === "warning" ? TriangleAlert : CircleCheck} size="sm" />
        <span>{hud.advice ?? "等待识别建议"}</span>
      </p>
    </section>
  );
};
