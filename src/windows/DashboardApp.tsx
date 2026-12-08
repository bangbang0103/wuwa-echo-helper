import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { LogIn, RefreshCw, UsersRound } from "lucide-react";
import { api, getOverviewData, isTauriEnvironment } from "../api";
import { AppShell } from "../pages/shell/AppShell";
import type { PageId } from "../pages/shell/NavRail";
import type { SyncView } from "../pages/shell/TopBar";
import { Button } from "../components/primitives/Button";
import { EmptyState } from "../components/composites/EmptyState";
import { ErrorState } from "../components/composites/ErrorState";
import { LoadingState } from "../components/composites/LoadingState";
import { WarningLine } from "../components/composites/WarningLine";
import {
  FAILURE_REASON,
  LoadingSurface,
  inferLoadingPhase,
  parseLoadingProgress,
} from "../pages/LoadingSurface";
import { OverviewPage } from "../pages/OverviewPage";
import { RosterPage } from "../pages/RosterPage";
import { CharacterPowerPage } from "../pages/CharacterPowerPage";
import { TeamsPage } from "../pages/TeamsPage";
import { BackpackPage } from "../pages/BackpackPage";
import { HistoryPage } from "../pages/HistoryPage";
import { OnboardingGate } from "../pages/OnboardingGate";
import {
  detectSyncError,
  formatRelativeTime,
  type LoadingMeta,
  type LoadingReason,
  type OverviewData,
  type ShellSnapshot,
} from "../types";

const PAGE_META: Record<PageId, { label: string; title: string }> = {
  overview: { label: "总览", title: "总览" },
  roster: { label: "角色墙", title: "角色墙" },
  teams: { label: "配队战力", title: "配队战力" },
  backpack: { label: "声骸背包", title: "声骸背包" },
  history: { label: "历史消息", title: "历史消息" },
};

const HISTORY_PAGE: PageId = "history";

const metaFromOverview = (data: OverviewData): LoadingMeta => ({
  accountName: data.shell.activePlayerName,
  accountUid: data.shell.activeUid,
  lastSyncAt: data.shell.kuroLastSyncAt,
  rosterCount: data.roster.length,
  equippedCount: data.equippedCount,
  backpackCount: data.backpack.length,
});

export const DashboardApp: React.FC = () => {
  const [page, setPage] = useState<PageId>("overview");
  const [powerCharacterId, setPowerCharacterId] = useState<string | null>(null);
  const [data, setData] = useState<OverviewData | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [onboardingDismissed, setOnboardingDismissed] = useState(false);
  const [trainingCharacterId, setTrainingCharacterId] = useState<string | null>(
    null
  );
  const [notice, setNotice] = useState<string | null>(null);
  const noticeTimer = useRef<number | null>(null);

  const showNotice = useCallback((message: string) => {
    setNotice(message);
    if (noticeTimer.current !== null) window.clearTimeout(noticeTimer.current);
    noticeTimer.current = window.setTimeout(() => setNotice(null), 5_000);
  }, []);

  useEffect(
    () => () => {
      if (noticeTimer.current !== null) window.clearTimeout(noticeTimer.current);
    },
    []
  );

  const load = useCallback(async () => {
    try {
      const next = await getOverviewData();
      setData(next);
      setLoadError(null);
      setTrainingCharacterId((previous) => {
        if (
          previous &&
          next.roster.some(
            (character) => character.characterId === previous
          )
        ) {
          return previous;
        }
        return next.trainingCharacterId;
      });
    } catch (error) {
      setLoadError(error instanceof Error ? error.message : String(error));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    setOnboardingDismissed(false);
  }, [data?.shell.activeUid]);

  useEffect(() => {
    if (!isTauriEnvironment()) return;

    let unlisten: (() => void) | undefined;
    listen<ShellSnapshot>("state-changed", (event) => {
      setData((previous) =>
        previous ? { ...previous, shell: event.payload } : previous
      );
      void load();
    })
      .then((stop) => {
        unlisten = stop;
      })
      .catch(() => {
        /* 事件不可用时仍保留手动刷新路径。 */
      });

    return () => {
      unlisten?.();
    };
  }, [load]);

  const runAction = useCallback(
    async (label: string, action: () => Promise<unknown>): Promise<boolean> => {
      try {
        await action();
        if (!isTauriEnvironment()) {
          showNotice(`预览模式：${label} 未连接 Tauri，未产生真实变更。`);
        }
        return true;
      } catch (error) {
        showNotice(
          `${label}失败：${error instanceof Error ? error.message : String(error)}`
        );
        return false;
      }
    },
    [showNotice]
  );

  const handleTrainingChange = useCallback(
    (characterId: string) => {
      const previous = trainingCharacterId;
      setTrainingCharacterId(characterId);
      void api.setActiveTrainingCharacter(characterId).catch((error) => {
        setTrainingCharacterId(previous);
        showNotice(
          `切换培养角色失败：${error instanceof Error ? error.message : String(error)}`
        );
        void load();
      });
    },
    [load, showNotice, trainingCharacterId]
  );

  const handleSync = useCallback(() => {
    void runAction("重新同步", () => api.runKuroSync(true));
  }, [runAction]);

  const handleReauthorize = useCallback(
    async () =>
      runAction("打开库街区登录窗口", () => api.openKuroLoginWindow()),
    [runAction]
  );

  const handleRetry = useCallback(async () => {
    await runAction("重试同步", () => api.runKuroSync(true));
    await load();
  }, [load, runAction]);

  const handleOpenSettings = useCallback(() => {
    showNotice("设置面板将在后续阶段提供。");
  }, [showNotice]);

  const onboardingActive =
    Boolean(data?.shell.needsOnboarding) && !onboardingDismissed;

  const navigate = useCallback(
    (next: PageId) => {
      if (onboardingActive) return;
      setPowerCharacterId(null);
      setPage(next);
    },
    [onboardingActive]
  );

  const handleEnterOverview = useCallback(() => {
    setOnboardingDismissed(true);
    setPowerCharacterId(null);
    setPage("overview");
    void load();
  }, [load]);

  const openCharacter = useCallback((characterId: string) => {
    setPage("roster");
    setPowerCharacterId(characterId);
  }, []);

  const closePower = useCallback(() => setPowerCharacterId(null), []);

  const openHistory = useCallback(() => {
    setPowerCharacterId(null);
    setPage(HISTORY_PAGE);
  }, []);

  const syncError = useMemo(
    () => (data ? detectSyncError(data.shell) : null),
    [data]
  );

  const phase = data ? inferLoadingPhase(data.shell) : "fetching-roster";
  const progress = data ? parseLoadingProgress(data.shell) : null;
  const reason: LoadingReason =
    !data || !data.shell.kuroLastSyncAt || data.shell.needsOnboarding
      ? "coldStart"
      : "panelOpen";

  const roster = data?.roster ?? [];
  const syncView: SyncView = useMemo(() => {
    if (!data) {
      return {
        state: "connecting",
        label: "库街区 · 正在连接",
        title: "正在读取本地档案",
      };
    }
    if (syncError) {
      return {
        state: "failed",
        label: "库街区 · 同步失败",
        title: syncError.message,
      };
    }
    if (!data.shell.kuroHasToken) {
      return {
        state: "warning",
        label: "库街区 · 尚未授权",
        title: "需要完成库街区授权后才能同步档案",
      };
    }
    if (data.shell.orb.isSyncing) {
      return {
        state: "syncing",
        label: progress
          ? `库街区 · 同步中 ${progress.done}/${progress.total}`
          : "库街区 · 同步中",
        title: data.shell.kuroSyncProgress ?? "正在同步库街区数据",
      };
    }
    if (data.shell.kuroLastSyncAt) {
      return {
        state: "ready",
        label: `库街区 · ${formatRelativeTime(data.shell.kuroLastSyncAt)}同步`,
        title: "库街区数据已同步",
      };
    }
    return {
      state: "warning",
      label: "库街区 · 尚未同步",
      title: "尚未完成首次库街区同步",
    };
  }, [data, progress, syncError]);

  const overviewSyncFailure = Boolean(data && syncError && roster.length === 0);
  const overviewSyncing = Boolean(
    data &&
      data.shell.orb.isSyncing &&
      roster.length === 0 &&
      !syncError
  );

  const retryButton = (
    <Button variant="primary" icon={RefreshCw} onClick={() => void load()}>
      重试读取
    </Button>
  );

  const loadingSurface = (failure: typeof syncError) => (
    <LoadingSurface
      phase={phase}
      progress={progress}
      reason={reason}
      failure={failure}
      meta={data ? metaFromOverview(data) : {}}
      onReauthorize={handleReauthorize}
      onRetry={() => void handleRetry()}
      onOpenHistory={openHistory}
    />
  );

  const dataGate = (label: string, ready: React.ReactNode) => {
    if (!data) {
      if (loadError) {
        return (
          <div className="page-placeholder">
            <ErrorState
              title="无法读取本地档案"
              description={loadError}
              actions={
                <>
                  {retryButton}
                  <Button variant="ghost" onClick={openHistory}>
                    查看历史消息
                  </Button>
                </>
              }
            />
          </div>
        );
      }

      return (
        <div className="page-placeholder">
          <LoadingState
            title={`正在读取${label}档案…`}
            description="本地档案尚未就绪；历史消息不依赖角色档案，可先前往查看。"
          />
        </div>
      );
    }

    if (syncError && roster.length === 0) {
      return (
        <div className="page-placeholder">
          <ErrorState
            title="同步未完成"
            description={
              FAILURE_REASON[syncError.kind] ?? "同步未完成，可稍后重试。"
            }
            actions={
              <>
                <Button
                  variant="primary"
                  icon={LogIn}
                  onClick={handleReauthorize}
                >
                  重新授权
                </Button>
                <Button variant="ghost" onClick={openHistory}>
                  查看历史消息
                </Button>
              </>
            }
          />
        </div>
      );
    }

    if (data.shell.orb.isSyncing && roster.length === 0) {
      return (
        <div className="page-placeholder">
          <LoadingState
            title={`正在同步${label}档案…`}
            description={
              data.shell.kuroSyncProgress ??
              "本地档案正在同步，完成后会自动进入该页面。"
            }
          />
        </div>
      );
    }

    if (roster.length === 0) {
      return (
        <div className="page-placeholder">
          <EmptyState
            icon={UsersRound}
            title="当前账号还没有角色档案"
            description={`${label}需要角色档案；请先完成库街区同步。历史消息可随时查看。`}
            actions={
              <>
                <Button variant="primary" icon={RefreshCw} onClick={handleSync}>
                  重新同步
                </Button>
                <Button variant="ghost" onClick={openHistory}>
                  查看历史消息
                </Button>
              </>
            }
          />
        </div>
      );
    }

    return ready;
  };

  const powerCharacter =
    powerCharacterId && data
      ? data.roster.find(
          (character) => character.characterId === powerCharacterId
        ) ?? null
      : null;

  let content: React.ReactNode;

  if (data && onboardingActive) {
    content = (
      <OnboardingGate
        shell={data.shell}
        onAuthorize={handleReauthorize}
        onRetry={handleRetry}
        onEnterOverview={handleEnterOverview}
      />
    );
  } else if (page === "history") {
    // 历史消息不依赖角色档案：独立数据就绪前的页面级状态，不锁死导航。
    if (!data) {
      content = loadError ? (
        <div className="page-placeholder">
          <ErrorState
            title="无法读取历史消息"
            description={loadError}
            actions={
              <>
                {retryButton}
                <Button variant="ghost" onClick={() => navigate("overview")}>
                  回到总览
                </Button>
              </>
            }
          />
        </div>
      ) : (
        <div className="page-placeholder">
          <LoadingState
            title="正在读取历史消息…"
            description="时间流与同步诊断需要读取本地同步日志。"
          />
        </div>
      );
    } else {
      content = (
        <HistoryPage
          shell={data.shell}
          syncLogs={data.syncLogs}
          roster={data.roster}
          syncError={syncError}
          onReauthorize={handleReauthorize}
          onRetry={() => void handleRetry()}
        />
      );
    }
  } else if (powerCharacterId) {
    content = dataGate(
      "角色战力计算",
      powerCharacter ? (
        <CharacterPowerPage
          character={powerCharacter}
          backpack={data?.backpack ?? []}
        />
      ) : (
        <div className="page-placeholder">
          <ErrorState
            title="角色档案不可用"
            description="该角色不在当前账号档案中，可能已在最近一次同步中移除。"
            actions={
              <Button variant="secondary" onClick={closePower}>
                返回角色墙
              </Button>
            }
          />
        </div>
      )
    );
  } else if (page === "roster") {
    content = dataGate(
      "角色墙",
      <RosterPage
        roster={roster}
        trainingCharacterId={trainingCharacterId}
        onOpenCharacter={openCharacter}
      />
    );
  } else if (page === "teams") {
    content = dataGate(
      "配队战力",
      data ? <TeamsPage teams={data.teams} roster={data.roster} /> : null
    );
  } else if (page === "backpack") {
    content = dataGate(
      "声骸背包",
      data ? (
        <BackpackPage
          data={data}
          trainingCharacterId={trainingCharacterId}
          onSync={handleSync}
          onOpenHistory={openHistory}
        />
      ) : null
    );
  } else if (page === "overview") {
    if (!data) {
      content = loadError ? (
        <div className="page-placeholder">
          <ErrorState
            title="无法读取本地档案"
            description={loadError}
            actions={
              <>
                {retryButton}
                <Button variant="ghost" onClick={openHistory}>
                  查看历史消息
                </Button>
              </>
            }
          />
        </div>
      ) : (
        loadingSurface(null)
      );
    } else if (overviewSyncFailure) {
      content = loadingSurface(syncError);
    } else if (overviewSyncing) {
      content = loadingSurface(null);
    } else {
      content = (
        <OverviewPage
          data={data}
          trainingCharacterId={trainingCharacterId}
          onSelectCharacter={handleTrainingChange}
          onSync={handleSync}
          onOpenHistory={openHistory}
          onOpenStopLoss={() => navigate("backpack")}
        />
      );
    }
  } else {
    content = null;
  }

  const statusText =
    notice ??
    (data
      ? data.shell.statusBanner
      : loadError
        ? "档案读取失败"
        : "正在连接本地档案…");

  const statusNote = data?.isPreview ? "本地预览 · 固定样例数据" : undefined;

  const syncNotice =
    syncError && roster.length > 0 && page !== "history" ? (
      <WarningLine
        title="同步未完成"
        detail={syncError.message}
        action={
          <Button variant="secondary" size="sm" onClick={handleReauthorize}>
            重新授权
          </Button>
        }
      />
    ) : undefined;

  const title = onboardingActive
    ? "初始化档案"
    : powerCharacterId
      ? "角色战力计算"
      : PAGE_META[page].title;

  return (
    <AppShell
      page={onboardingActive ? "overview" : page}
      title={title}
      back={
        powerCharacterId
          ? { label: "角色墙", onClick: closePower }
          : undefined
      }
      onNavigate={navigate}
      characters={roster}
      trainingCharacterId={trainingCharacterId}
      onTrainingChange={handleTrainingChange}
      sync={syncView}
      onOpenSettings={handleOpenSettings}
      navDisabled={onboardingActive}
      notice={syncNotice}
      statusText={statusText}
      statusNote={statusNote}
    >
      {content}
    </AppShell>
  );
};
