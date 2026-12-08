import React from "react";

export interface TickProps {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  major?: boolean;
}

/** 刻度线：只服务评分弧与进度轨。 */
export const Tick: React.FC<TickProps> = ({ x1, y1, x2, y2, major = false }) => (
  <line
    x1={x1}
    y1={y1}
    x2={x2}
    y2={y2}
    className={major ? "tick tick--major" : "tick"}
  />
);
