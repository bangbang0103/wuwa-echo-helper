import React, { useEffect, useState } from "react";
import {
  ArrowRight,
  CircleCheck,
  CloudDownload,
  Database,
  KeyRound,
  LogIn,
  RotateCw,
  ShieldCheck,
  TriangleAlert,
} from "lucide-react";
import type {
  LoadingPhase,
  LoadingProgress,
  ShellSnapshot,
  SyncError,
} from "../types";
import { Button } from "../components/primitives/Button";
import { Icon } from "../components/primitives/Icon";
import { Num } from "../components/primitives/Num";
import { ProgressStage } from "../components/composites/ProgressStage";
import {
  FAILURE_REASON,
  inferLoadingPhase,
  parseLoadingProgress,
} from "./LoadingSurface";

// TODO(backend): Rust 创建并聚焦 kuro-login 小窗口、保存凭证、自动启动全量同步，
// 并在完成后推送 needsOnboarding=false 的 shell 状态；前端不接触手机号、验证码或凭证。

export interface OnboardingGateProps {
  shell: ShellSnapshot;
  onAuthorize: () => Promise<boolean>;
  onRetry: () => Promise<void>;
  onEnterOverview: () => void;
}

type GateState = "unauthorized" | "authorizing" | "failed" | "complete";

const COPY: Record<
  GateState,
  { title: string; description: string; status: string }
> = {
  unauthorized: {
    title: "连接库街区，开始初始化",
    description:
      "首次启动需要从库街区同步全账号角色与已装备声骸。授权使用库街区官方登录窗口完成。",
    status: "等待授权",
  },
  authorizing: {
    title: "正在同步你的声骸档案",
    description:
      "授权已完成，助手正在拉取角色与详情并写入本地。请保持游戏与助手运行，通常需要 15–30 秒。",
    status: "正在全量同步",
  },
  failed: {
    title: "初始化未完成",
    description:
      "同步没有完成。可以先重新授权，或保留当前凭证直接重试同步。",
    status: "同步未完成",
  },
  complete: {
    title: "档案已就绪",
    description:
      "全量同步已完成。可以进入总览查看评分、角色墙与配队；之后打开主面板不会再要求初始化。",
    status: "已就绪",
  },
};

const STATE_ICON = {
  unauthorized: KeyRound,
  authorizing: CloudDownload,
  failed: TriangleAlert,
  complete: CircleCheck,
} as const;

const STEPS = [
  {
    index: "01",
    title: "官方窗口授权",
    description:
      "在独立的小窗口中打开库街区官方页面，由官方页面完成手机号与验证码验证。",
  },
  {
    index: "02",
    title: "拉取角色与详情",
    description:
      "读取账号下的共鸣者列表与角色详情，只请求同步所需的只读数据。",
  },
  {
    index: "03",
    title: "写入本地档案",
    description:
      "凭证由本机加密保存，验证码不进入日志、数据库或状态事件。",
  },
] as const;

function nextPhase(shell: ShellSnapshot, state: GateState): LoadingPhase {
  if (state === "complete") return "ready";
  if (state === "unauthorized") return "awaiting-auth";
  return inferLoadingPhase(shell);
}

function syncCopy(
  state: GateState,
  progress: LoadingProgress | null
): string {
  if (state === "complete") return "全量同步已完成，可以进入总览。";
  if (state === "failed") {
    return "登录失败不会启动同步；同步失败也不会删除已保存的登录凭证。";
  }
  if (state === "authorizing") {
    return progress
      ? `全量同步进行中：${progress.done} / ${progress.total}。完成后会自动进入可查看状态。`
      : "授权完成后会自动执行全量同步，完成后进入总览。";
  }
  return "授权完成后将自动执行全量同步；不会读取剪贴板，也不需要手动粘贴凭证。";
}

function stateFor(
  shell: ShellSnapshot,
  syncError: SyncError | null,
  requested: boolean
): GateState {
  if (syncError) return "failed";
  const complete =
    shell.kuroHasToken &&
    Boolean(shell.kuroLastSyncAt) &&
    !shell.orb.isSyncing;
  if (complete) return "complete";
  if (shell.kuroHasToken || requested) return "authorizing";
  return "unauthorized";
}

/**
 * 冷启动引导：授权入口 + 阶段进度 + 全量同步 + 进入总览。
 * 不提供跳过、文本凭证导入、剪贴板读取或原生登录表单。
 */
export const OnboardingGate: React.FC<OnboardingGateProps> = ({
  shell,
  onAuthorize,
  onRetry,
  onEnterOverview,
}) => {
  const [requested, setRequested] = useState(false);
  const [busy, setBusy] = useState<"authorize" | "retry" | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);

  const syncError = shell.syncError ?? null;
  const state = stateFor(shell, syncError, requested);
  const progress = state === "complete" ? null : parseLoadingProgress(shell);
  const phase = nextPhase(shell, state);
  const copy = COPY[state];
  const StateIcon = STATE_ICON[state];

  useEffect(() => {
    setActionError(null);
  }, [state]);

  const authorize = async () => {
    if (busy) return;
    setBusy("authorize");
    setActionError(null);
    try {
      const opened = await onAuthorize();
      if (opened) setRequested(true);
      else setActionError("未能打开库街区登录窗口，请稍后重试。");
    } catch (error) {
      setActionError(
        `打开库街区登录窗口失败：${
          error instanceof Error ? error.message : String(error)
        }`
      );
    } finally {
      setBusy(null);
    }
  };

  const retry = async () => {
    if (busy) return;
    setBusy("retry");
    setActionError(null);
    try {
      await onRetry();
    } finally {
      setBusy(null);
    }
  };

  const failureText = syncError
    ? FAILURE_REASON[syncError.kind] ?? "同步未完成，可稍后重试。"
    : null;

  return (
    <section
      className="onboarding-gate"
      data-state={state}
      aria-labelledby="onboarding-title"
    >
      <div className="onboarding-gate__main">
        <div className="onboarding-gate__heading">
          <span className="onboarding-gate__mark" aria-hidden="true">
            <Icon as={StateIcon} size="lg" />
          </span>
          <div className="onboarding-gate__heading-text">
            <h2 id="onboarding-title" className="onboarding-gate__title">
              {copy.title}
            </h2>
            <p className="onboarding-gate__description">{copy.description}</p>
          </div>
        </div>

        <div
          className="onboarding-gate__status"
          role="status"
          aria-live="polite"
        >
          <span className="onboarding-gate__status-dot" aria-hidden="true" />
          <span className="onboarding-gate__status-label">{copy.status}</span>
          <span className="onboarding-gate__status-note">
            {state === "failed" && failureText
              ? failureText
              : state === "complete"
                ? `已写入 ${shell.rosterCount} 名角色`
                : "首次全量同步通常需要 15–30 秒"}
          </span>
        </div>

        <div className="onboarding-gate__actions">
          {state === "unauthorized" ? (
            <Button
              variant="primary"
              icon={LogIn}
              onClick={() => void authorize()}
              disabled={busy !== null}
            >
              打开库街区登录
            </Button>
          ) : null}

          {state === "authorizing" ? (
            <Button
              variant="secondary"
              icon={LogIn}
              onClick={() => void authorize()}
              disabled={busy !== null}
            >
              重新打开登录窗口
            </Button>
          ) : null}

          {state === "failed" ? (
            <>
              <Button
                variant="primary"
                icon={LogIn}
                onClick={() => void authorize()}
                disabled={busy !== null}
              >
                重新授权
              </Button>
              <Button
                variant="secondary"
                icon={RotateCw}
                onClick={() => void retry()}
                disabled={busy !== null}
              >
                重试同步
              </Button>
            </>
          ) : null}

          {state === "complete" ? (
            <Button
              variant="primary"
              icon={ArrowRight}
              onClick={onEnterOverview}
            >
              进入总览
            </Button>
          ) : null}
        </div>

        {actionError ? (
          <p className="onboarding-gate__action-error" role="alert">
            <Icon as={TriangleAlert} size="sm" />
            {actionError}
          </p>
        ) : null}

        <div className="onboarding-gate__progress">
          <div className="onboarding-gate__section-head">
            <span className="onboarding-gate__section-title">同步阶段</span>
            <span className="onboarding-gate__section-meta">
              {state === "complete"
                ? "全部完成"
                : state === "authorizing"
                  ? "进行中"
                  : state === "failed"
                    ? "未完成"
                    : "等待开始"}
            </span>
          </div>
          <ProgressStage phase={phase} progress={progress} />
          <p className="onboarding-gate__sync-note">
            <Icon as={CloudDownload} size="sm" />
            <span>{syncCopy(state, progress)}</span>
          </p>
        </div>

        <div className="onboarding-gate__assurance">
          <Icon as={ShieldCheck} size="sm" />
          <span>
            登录窗口由助手独立创建并只开放官方白名单页面；界面只持有入口与结果状态。
            失败不会清除已保存凭证，也不提供手动凭证输入或原生验证码入口。
          </span>
        </div>
      </div>

      <aside className="onboarding-gate__aside" aria-label="初始化说明">
        <div className="onboarding-gate__aside-head">
          <span className="onboarding-gate__aside-title">本次会做什么</span>
          <span className="onboarding-gate__aside-sub">只读、可重试</span>
        </div>
        <ol className="onboarding-gate__steps">
          {STEPS.map((step) => (
            <li key={step.index} className="onboarding-gate__step">
              <span className="onboarding-gate__step-index" aria-hidden="true">
                {step.index}
              </span>
              <span className="onboarding-gate__step-text">
                <strong>{step.title}</strong>
                <span>{step.description}</span>
              </span>
            </li>
          ))}
        </ol>

        <div className="onboarding-gate__aside-summary">
          <span className="onboarding-gate__aside-summary-label">账号</span>
          <span className="onboarding-gate__aside-summary-value">
            {shell.activePlayerName || "待授权"}
          </span>
          <span className="onboarding-gate__aside-summary-label">UID</span>
          <span className="onboarding-gate__aside-summary-value num">
            {shell.activeUid || "—"}
          </span>
          <span className="onboarding-gate__aside-summary-label">档案规模</span>
          <span className="onboarding-gate__aside-summary-value">
            <Num value={shell.rosterCount} /> 名角色 ·{" "}
            <Num value={shell.backpackCount} /> 件声骸
          </span>
        </div>

        <p className="onboarding-gate__aside-note">
          <Icon as={Database} size="sm" />
          <span>
            首次初始化必须完成授权，完成后会从总览开始。
          </span>
        </p>
      </aside>
    </section>
  );
};
