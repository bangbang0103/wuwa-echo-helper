import React from "react";
import type { LoadingPhase } from "../../types";
import { Bar } from "../primitives/Bar";
import { Num } from "../primitives/Num";
import { Node, type NodeState } from "../primitives/Node";

export interface ProgressStageProps {
  phase: LoadingPhase;
  progress?: { done: number; total: number } | null;
}

const STEPS = ["授权", "拉取角色", "拉取详情", "写入本地"] as const;

const PHASE_INDEX: Record<LoadingPhase, number> = {
  "awaiting-auth": 0,
  "fetching-roster": 1,
  "fetching-details": 2,
  writing: 3,
  ready: 4,
};

function stateFor(index: number, current: number): NodeState {
  if (current > index) return "complete";
  if (current === index) return "active";
  return "pending";
}

/** 同步阶段条：授权 → 拉取角色 → 拉取详情 → 写入本地。 */
export const ProgressStage: React.FC<ProgressStageProps> = ({
  phase,
  progress,
}) => {
  const current = PHASE_INDEX[phase];
  const ratio =
    progress && progress.total > 0
      ? Math.min(1, Math.max(0, progress.done / progress.total))
      : 0;

  return (
    <div>
      <ol className="progress-stage" aria-label="同步阶段">
        {STEPS.map((label, index) => {
          const state = stateFor(index, current);
          return (
            <li
              key={label}
              className="progress-stage__step"
              data-state={state}
              aria-current={state === "active" ? "step" : undefined}
            >
              <span className="progress-stage__marker">
                <Node state={state} />
              </span>
              <span className="progress-stage__label">{label}</span>
            </li>
          );
        })}
      </ol>
      {progress && progress.total > 0 ? (
        <div className="progress-stage__progress">
          <Bar ratio={ratio} tone="focus" ariaLabel="同步进度" />
          <Num
            value={`${progress.done} / ${progress.total}`}
            className="progress-stage__count"
          />
        </div>
      ) : null}
    </div>
  );
};
