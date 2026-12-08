import React from "react";
import { formatScore } from "../../types";
import { Num } from "../primitives/Num";
import { Tick } from "../primitives/Tick";
import { GradeTag } from "./GradeTag";

export interface ScoreArcProps {
  /** 0–100 */
  score: number;
  grade: string;
  label: string;
  className?: string;
}

const VIEW_W = 320;
const VIEW_H = 132;
const CENTER_X = 160;
const CENTER_Y = 198;
const RADIUS = 170;
const START_DEG = 155;
const SWEEP_DEG = 130;
const MARKER_RADIUS = 5;

const toRad = (deg: number) => (deg * Math.PI) / 180;

function pointAt(deg: number, radius = RADIUS) {
  return {
    x: CENTER_X + radius * Math.cos(toRad(deg)),
    y: CENTER_Y - radius * Math.sin(toRad(deg)),
  };
}

const clamp01 = (value: number) => Math.min(1, Math.max(0, value));

const start = pointAt(START_DEG);
const end = pointAt(START_DEG - SWEEP_DEG);
const trackPath = `M ${start.x.toFixed(2)} ${start.y.toFixed(2)} A ${RADIUS} ${RADIUS} 0 0 1 ${end.x.toFixed(2)} ${end.y.toFixed(2)}`;

const TICKS = Array.from({ length: 11 }, (_, index) => {
  const t = index / 10;
  const angle = START_DEG - SWEEP_DEG * t;
  const major = index % 5 === 0;
  const outer = pointAt(angle);
  const inner = pointAt(angle, RADIUS - (major ? 10 : 5));
  return { ...outer, x2: inner.x, y2: inner.y, major };
});

function markerPath(x: number, y: number): string {
  return [
    `M ${x.toFixed(2)} ${(y - MARKER_RADIUS).toFixed(2)}`,
    `L ${(x + MARKER_RADIUS).toFixed(2)} ${y.toFixed(2)}`,
    `L ${x.toFixed(2)} ${(y + MARKER_RADIUS).toFixed(2)}`,
    `L ${(x - MARKER_RADIUS).toFixed(2)} ${y.toFixed(2)}`,
    "Z",
  ].join(" ");
}

/** 评分刻度弧：只用于总览聚焦块与导出卡片。 */
export const ScoreArc: React.FC<ScoreArcProps> = ({
  score,
  grade,
  label,
  className,
}) => {
  const safeScore = Number.isFinite(score) ? score : 0;
  const displayScore = formatScore(safeScore, 1);
  const fraction = clamp01(safeScore / 100);
  const markerAngle = START_DEG - SWEEP_DEG * fraction;
  const marker = pointAt(markerAngle);
  const progressPath =
    fraction > 0
      ? `M ${start.x.toFixed(2)} ${start.y.toFixed(2)} A ${RADIUS} ${RADIUS} 0 0 1 ${marker.x.toFixed(2)} ${marker.y.toFixed(2)}`
      : "";

  return (
    <div
      className={["score-arc", className ?? ""].filter(Boolean).join(" ")}
      role="img"
      aria-label={`综合评分 ${displayScore} 分，评级 ${grade}`}
    >
      <svg
        className="score-arc__svg"
        viewBox={`0 0 ${VIEW_W} ${VIEW_H}`}
        preserveAspectRatio="xMidYMid meet"
        aria-hidden="true"
      >
        <path className="score-arc__track" d={trackPath} />
        {TICKS.map((tick, index) => (
          <Tick
            key={index}
            x1={tick.x}
            y1={tick.y}
            x2={tick.x2}
            y2={tick.y2}
            major={tick.major}
          />
        ))}
        {progressPath ? (
          <path className="score-arc__progress" d={progressPath} />
        ) : null}
        <path
          className="score-arc__marker"
          d={markerPath(marker.x, marker.y)}
        />
      </svg>
      <span className="score-arc__readout">
        <Num value={displayScore} className="score-arc__value" />
        <span className="score-arc__caption">
          <span>{label}</span>
          <span aria-hidden="true">·</span>
          <GradeTag grade={grade} />
        </span>
      </span>
    </div>
  );
};
