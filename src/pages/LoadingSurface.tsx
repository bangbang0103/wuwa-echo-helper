import React, { useEffect, useState } from "react";
import { History, LogIn, RotateCw } from "lucide-react";
import {
  formatRelativeTime,
  type LoadingMeta,
  type LoadingPhase,
  type LoadingProgress,
  type LoadingReason,
  type ShellSnapshot,
  type SyncError,
} from "../types";
import { Button } from "../components/primitives/Button";
import { Num } from "../components/primitives/Num";
import { Text } from "../components/primitives/Text";
import { ErrorState } from "../components/composites/ErrorState";
import { LoadingState } from "../components/composites/LoadingState";
import { ProgressStage } from "../components/composites/ProgressStage";

export interface LoadingSurfaceProps {
  phase: LoadingPhase;
  progress?: LoadingProgress | null;
  reason: LoadingReason;
  failure?: SyncError | null;
  meta: LoadingMeta;
  onReauthorize: () => void;
  onRetry: () => void;
  onOpenHistory: () => void;
}

export const FAILURE_REASON: Record<SyncError["kind"], string> = {
  auth_expired: "库街区登录已过期，需要重新授权。",
  privacy_off: "库街区展示权限未开启，请在库街区设置中开启后重试。",
  interrupted: "同步被中断，可稍后重试。",
  rate_limited: "同步被中断，可稍后重试。",
};

const REASON_TEXT: Record<LoadingReason, string> = {
  coldStart: "首次启动需要从库街区同步全账号数据，通常需要 15–30 秒。",
  panelOpen: "本地数据尚未就绪或正在同步。",
};

function stageText(phase: LoadingPhase, progress?: LoadingProgress | null): string {
  switch (phase) {
    case "awaiting-auth":
      return "正在等待库街区授权，请在登录窗口完成手机号验证。";
    case "fetching-roster":
      return "正在获取已拥有角色…";
    case "fetching-details":
      return progress
        ? `正在同步角色详情（${progress.done} / ${progress.total}）…`
        : "正在同步角色详情…";
    case "writing":
      return "正在写入本地档案…";
    case "ready":
      return "数据就绪";
    default:
      return "正在准备声骸档案…";
  }
}

/** 从壳层进度推断阶段；真实环境与预览共用。 */
export function inferLoadingPhase(shell: ShellSnapshot): LoadingPhase {
  const progress = shell.kuroSyncProgress ?? "";
  if (/(等待|授权|登录窗口|验证)/.test(progress)) return "awaiting-auth";
  if (/(角色详情|详情)/.test(progress)) return "fetching-details";
  if (/(写入|本地档案)/.test(progress)) return "writing";
  if (/角色/.test(progress)) return "fetching-roster";
  if (!shell.kuroHasToken || shell.needsOnboarding) return "awaiting-auth";
  return shell.kuroLastSyncAt ? "fetching-roster" : "awaiting-auth";
}

export function parseLoadingProgress(shell: ShellSnapshot): LoadingProgress | null {
  const match = /(\d+)\s*\/\s*(\d+)/.exec(shell.kuroSyncProgress ?? "");
  if (!match) return null;
  const done = Number(match[1]);
  const total = Number(match[2]);
  if (!Number.isFinite(done) || !Number.isFinite(total) || total <= 0) return null;
  return { done, total };
}

/**
 * 数据未就绪的过渡表面：阶段 + 进度 + 等待原因 + 失败时的可执行操作。
 * 约 250ms 延迟显示，避免快速就绪时闪烁。
 */
export const LoadingSurface: React.FC<LoadingSurfaceProps> = ({
  phase,
  progress,
  reason,
  failure,
  meta,
  onReauthorize,
  onRetry,
  onOpenHistory,
}) => {
  const [visible, setVisible] = useState(false);

  useEffect(() => {
    if (failure) {
      setVisible(true);
      return;
    }
    const timer = window.setTimeout(() => setVisible(true), 250);
    return () => window.clearTimeout(timer);
  }, [failure]);

  if (!visible) {
    return (
      <div
        className="loading-surface loading-surface--pending"
        aria-busy="true"
      />
    );
  }

  return (
    <div className="loading-surface" aria-busy={failure ? undefined : "true"}>
      <div className="loading-surface__body">
        {failure ? (
          <ErrorState
            title="同步未完成"
            description={FAILURE_REASON[failure.kind] ?? "同步未完成，可稍后重试。"}
            actions={
              <>
                <Button variant="primary" icon={LogIn} onClick={onReauthorize}>
                  重新授权
                </Button>
                <Button variant="secondary" icon={RotateCw} onClick={onRetry}>
                  重试同步
                </Button>
                <Button variant="ghost" icon={History} onClick={onOpenHistory}>
                  查看历史消息
                </Button>
              </>
            }
          />
        ) : (
          <>
            <LoadingState
              title="正在准备声骸档案"
              description={stageText(phase, progress)}
            />
            <ProgressStage phase={phase} progress={progress} />
            <Text as="p" variant="meta" className="loading-surface__reason">
              {REASON_TEXT[reason]}
            </Text>
          </>
        )}
      </div>

      <aside className="loading-surface__meta" aria-label="档案状态">
        <Text as="h2" variant="meta" className="loading-surface__meta-title">
          档案状态
        </Text>
        <dl className="loading-surface__meta-list">
          <div className="loading-surface__meta-row">
            <dt>账号</dt>
            <dd>{meta.accountName ?? "—"}</dd>
          </div>
          <div className="loading-surface__meta-row">
            <dt>UID</dt>
            <dd className="num">{meta.accountUid ?? "—"}</dd>
          </div>
          <div className="loading-surface__meta-row">
            <dt>上次同步</dt>
            <dd>{formatRelativeTime(meta.lastSyncAt)}</dd>
          </div>
          <div className="loading-surface__meta-row">
            <dt>角色</dt>
            <dd>
              {typeof meta.rosterCount === "number" ? (
                <Num value={meta.rosterCount} />
              ) : (
                "—"
              )}
            </dd>
          </div>
          <div className="loading-surface__meta-row">
            <dt>装备声骸</dt>
            <dd>
              {typeof meta.equippedCount === "number" ? (
                <Num value={meta.equippedCount} />
              ) : (
                "—"
              )}
            </dd>
          </div>
          <div className="loading-surface__meta-row">
            <dt>背包声骸</dt>
            <dd>
              {typeof meta.backpackCount === "number" ? (
                <Num value={meta.backpackCount} />
              ) : (
                "—"
              )}
            </dd>
          </div>
        </dl>
      </aside>
    </div>
  );
};
