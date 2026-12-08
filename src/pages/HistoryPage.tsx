import React, { useMemo, useState } from "react";
import {
  CheckCheck,
  Clock3,
  RefreshCw,
  ShieldAlert,
} from "lucide-react";
import {
  formatRelativeTime,
  normalizeTimestamp,
  type RosterCharacter,
  type ShellSnapshot,
  type SyncError,
  type SyncLogItem,
  type SyncLogsData,
} from "../types";
import { Avatar } from "../components/primitives/Avatar";
import { Button } from "../components/primitives/Button";
import { GradeTag } from "../components/composites/GradeTag";
import { Icon } from "../components/primitives/Icon";
import { Node } from "../components/primitives/Node";
import { Num } from "../components/primitives/Num";
import { Tooltip } from "../components/primitives/Tooltip";
import { EmptyState } from "../components/composites/EmptyState";
import { LoadingState } from "../components/composites/LoadingState";
import { SyncStatusChip, type SyncState } from "../components/composites/SyncStatusChip";
import { UnderlineTabs } from "../components/patterns/UnderlineTabs";

export interface HistoryPageProps {
  shell: ShellSnapshot;
  syncLogs: SyncLogsData;
  roster: RosterCharacter[];
  syncError: SyncError | null;
  onReauthorize: () => void;
  onRetry: () => void;
}

type EntryKind = "echo" | "sync" | "auth";

interface TimelineEntry {
  id: string;
  kind: EntryKind;
  timestamp: string;
  title: string;
  detail: string;
  status: string;
  characterName: string;
  avatarUrl: string | null;
  echoIconUrl: string | null;
  score: number | null;
  grade: string | null;
}

const RETENTION_MS = 90 * 24 * 60 * 60 * 1000;
const FILTERS = [
  { id: "all", label: "全部" },
  { id: "echo", label: "声骸入库" },
  { id: "sync", label: "同步日志" },
  { id: "auth", label: "登录提醒" },
];

const KIND_LABEL: Record<EntryKind, string> = {
  echo: "声骸入库",
  sync: "同步日志",
  auth: "登录提醒",
};

const SYNC_ERROR_ENTRY: Record<
  SyncError["kind"],
  { kind: EntryKind; title: string }
> = {
  auth_expired: { kind: "auth", title: "库街区登录态失效" },
  privacy_off: { kind: "sync", title: "库街区展示权限关闭" },
  interrupted: { kind: "sync", title: "同步被中断" },
  rate_limited: { kind: "sync", title: "同步被限流" },
};

function inferKind(log: SyncLogItem): EntryKind {
  if (log.kind) return log.kind;
  if (/登录|授权|失效/.test(`${log.pageType}${log.summary}`)) return "auth";
  if (/识别|声骸/.test(`${log.pageType}${log.summary}`)) return "echo";
  return "sync";
}

function emptyAvatar(name: string, roster: RosterCharacter[]): string | null {
  return (
    roster.find((character) => character.name === name)?.avatarUrl ?? null
  );
}

/** 历史消息：时间流 + 同步诊断。 */
export const HistoryPage: React.FC<HistoryPageProps> = ({
  shell,
  syncLogs,
  roster,
  syncError,
  onReauthorize,
  onRetry,
}) => {
  const [filter, setFilter] = useState("all");
  const [readIds, setReadIds] = useState<Set<string>>(() => new Set());
  const [clearedIds, setClearedIds] = useState<Set<string>>(() => new Set());

  const entries = useMemo<TimelineEntry[]>(() => {
    const now = Date.now();
    // TODO(backend): 当前 SyncLogItem 不含 echoIconUrl / bestCharacter / score / grade 时，
    // 时间流只能降级展示；需要 Rust 扩充同步事件字段。
    const fromLogs: TimelineEntry[] = syncLogs.logs
      .map((log, logIndex) => {
        const timestamp = normalizeTimestamp(log.timestamp);
        if (!timestamp) return null;
        const age = now - Date.parse(timestamp);
        if (age > RETENTION_MS) return null;
        const kind = inferKind(log);
        const bestName = log.bestCharacterName ?? log.characterName;
        return {
          id: `${logIndex}-${log.timestamp}-${log.pageType}-${log.characterName}-${log.summary}`,
          kind,
          timestamp,
          title:
            kind === "echo"
              ? `${log.echoName ?? "新声骸入库"} · ${log.status || "已入库"}`
              : log.pageType || KIND_LABEL[kind],
          detail: log.summary,
          status: log.status,
          characterName: bestName,
          avatarUrl:
            log.bestCharacterAvatarUrl ?? emptyAvatar(bestName, roster),
          echoIconUrl: log.echoIconUrl ?? null,
          score: log.score ?? null,
          grade: log.grade ?? null,
        };
      })
      .filter((entry): entry is TimelineEntry => entry !== null);

    if (syncError) {
      const timestamp =
        normalizeTimestamp(syncError.at) ?? new Date(now).toISOString();
      const errorEntry = SYNC_ERROR_ENTRY[syncError.kind];
      fromLogs.unshift({
        id: `sync-error-${timestamp}`,
        kind: errorEntry.kind,
        timestamp,
        title: errorEntry.title,
        detail: syncError.message,
        status: "需要处理",
        characterName: shell.activePlayerName,
        avatarUrl: null,
        echoIconUrl: null,
        score: null,
        grade: null,
      });
    }

    return fromLogs.sort(
      (a, b) => Date.parse(b.timestamp) - Date.parse(a.timestamp)
    );
  }, [roster, shell.activePlayerName, syncError, syncLogs.logs]);

  const filteredEntries = entries.filter((entry) => {
    if (clearedIds.has(entry.id)) return false;
    return filter === "all" || entry.kind === filter;
  });
  const latestEcho = entries.find((entry) => entry.kind === "echo") ?? null;
  const hasSynced = Boolean(shell.kuroLastSyncAt);
  const connectionState: SyncState = syncError
    ? "failed"
    : syncLogs.isSyncing
      ? "syncing"
      : shell.kuroHasToken && hasSynced
        ? "ready"
        : "warning";
  const connectionLabel = syncError
    ? "库街区 · 同步失败"
    : syncLogs.isSyncing
      ? "库街区 · 同步中"
      : !shell.kuroHasToken
        ? "库街区 · 尚未授权"
        : hasSynced
          ? "库街区 · 已连接"
          : "库街区 · 尚未同步";

  const markRead = (id: string) => {
    setReadIds((previous) => {
      const next = new Set(previous);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const clearRead = () => {
    // TODO(backend): 已读状态与 3 个月保留期清理需要持久化；当前仅维护页面会话。
    setClearedIds((previous) => new Set([...previous, ...readIds]));
    setReadIds(new Set());
  };

  return (
    <div className="history-page">
      <section className="history-feed-panel" aria-label="历史消息时间流">
        <div className="history-panel-head">
          <div>
            <h2>时间流</h2>
            <p>仅展示最近 3 个月的记录 · 超期清理待后端实现</p>
          </div>
          <Button
            variant="secondary"
            size="sm"
            icon={CheckCheck}
            disabled={readIds.size === 0}
            onClick={clearRead}
          >
            清空已读
          </Button>
        </div>

        <UnderlineTabs
          items={FILTERS}
          value={filter}
          onChange={setFilter}
          panelId="history-filter-panel"
          ariaLabel="消息类型筛选"
        />

        <div
          id="history-filter-panel"
          role="tabpanel"
          aria-labelledby={`history-filter-panel-tab-${filter}`}
          className="timeline-feed"
        >
          {syncLogs.isSyncing && entries.length === 0 ? (
            <LoadingState
              title="正在读取历史消息…"
              description="同步进行中，时间流会在日志写入后自动刷新。"
            />
          ) : filteredEntries.length > 0 ? (
            filteredEntries.map((entry) => {
              const read = readIds.has(entry.id);
              return (
                <article
                  className="timeline-item"
                  key={entry.id}
                  data-read={read ? "true" : undefined}
                >
                  <span className="timeline-item__rail" aria-hidden="true">
                    <Node state={read ? "pending" : "active"} />
                  </span>
                  <div className="timeline-item__content">
                    <header className="timeline-item__head">
                      <span className="timeline-item__kind">
                        {KIND_LABEL[entry.kind]}
                      </span>
                      <time
                        className="timeline-item__time"
                        dateTime={entry.timestamp}
                        title={new Date(entry.timestamp).toLocaleString("zh-CN")}
                      >
                        {formatRelativeTime(entry.timestamp)}
                      </time>
                      <span
                        className={[
                          "timeline-item__status",
                          entry.kind === "auth" ||
                          /失败|错误|失效|需要处理/.test(entry.status)
                            ? "timeline-item__status--danger"
                            : "",
                        ]
                          .filter(Boolean)
                          .join(" ")}
                      >
                        {entry.status}
                      </span>
                      <Button
                        variant="ghost"
                        size="sm"
                        onClick={() => markRead(entry.id)}
                        ariaLabel={read ? "标记为未读" : "标记为已读"}
                      >
                        {read ? "已读" : "标记已读"}
                      </Button>
                    </header>
                    <div className="timeline-item__body">
                      <span className="timeline-item__visual">
                        {entry.kind === "echo" ? (
                          <Avatar
                            src={entry.echoIconUrl ?? entry.avatarUrl}
                            name={entry.title}
                            size="lg"
                          />
                        ) : (
                          <span className="timeline-item__kind-icon">
                            <Icon
                              as={
                                entry.kind === "auth"
                                  ? ShieldAlert
                                  : RefreshCw
                              }
                              size="md"
                            />
                          </span>
                        )}
                      </span>
                      <span className="timeline-item__text">
                        <Tooltip label={entry.title} whenTruncated block>
                          <strong
                            className="timeline-item__title truncate"
                            data-truncate="true"
                          >
                            {entry.title}
                          </strong>
                        </Tooltip>
                        <span className="timeline-item__detail">
                          {entry.detail}
                        </span>
                        {entry.kind === "echo" ? (
                          <span className="timeline-item__best">
                            <Avatar
                              src={entry.avatarUrl}
                              name={entry.characterName}
                              size="sm"
                            />
                            <span>最高适配 {entry.characterName}</span>
                          </span>
                        ) : null}
                      </span>
                      {entry.kind === "echo" && entry.score !== null ? (
                        <span className="timeline-item__score">
                          <Num value={entry.score.toFixed(1)} />
                          {entry.grade ? <GradeTag grade={entry.grade} /> : null}
                        </span>
                      ) : null}
                    </div>
                  </div>
                </article>
              );
            })
          ) : (
            <EmptyState
              icon={Clock3}
              title={entries.length === 0 ? "暂无历史消息" : "没有匹配的消息"}
              description={
                entries.length === 0
                  ? "完成首次库街区同步或游戏内识别后，入库记录与同步日志会出现在这里。"
                  : "切换消息类型筛选，或清空已读后查看剩余记录。"
              }
              actions={
                entries.length === 0 ? undefined : (
                  <Button variant="secondary" onClick={() => setFilter("all")}>
                    查看全部消息
                  </Button>
                )
              }
            />
          )}
        </div>
      </section>

      <aside className="diagnostics-panel" aria-label="同步与诊断">
        <div className="history-panel-head">
          <div>
            <h2>同步与诊断</h2>
            <p>连接、识别与错误处理入口</p>
          </div>
          <SyncStatusChip state={connectionState} label={connectionLabel} />
        </div>

        <div className="diagnostics-list">
          <div className="diagnostic-row">
            <span>上次同步</span>
            <b>
              {formatRelativeTime(normalizeTimestamp(shell.kuroLastSyncAt))}
            </b>
          </div>
          <div className="diagnostic-row">
            <span>消息保留</span>
            <b>最近 3 个月</b>
          </div>
        </div>

        <section className="diagnostics-section">
          <h3>最近识别结果</h3>
          {latestEcho ? (
            <div className="diagnostics-result">
              <Avatar
                src={latestEcho.echoIconUrl ?? latestEcho.avatarUrl}
                name={latestEcho.title}
                size="md"
              />
              <span className="diagnostics-result__text">
                <b>{latestEcho.title}</b>
                <small>最高适配 {latestEcho.characterName}</small>
              </span>
              {latestEcho.score !== null ? (
                <Num value={latestEcho.score.toFixed(1)} />
              ) : null}
            </div>
          ) : (
            <p className="diagnostics-empty">暂无视觉识别记录。</p>
          )}
        </section>

        <section className="diagnostics-section">
          <h3>错误原因</h3>
          <p
            className={
              syncError
                ? "diagnostics-error diagnostics-error--warning"
                : "diagnostics-error"
            }
          >
            {syncError
              ? `${syncError.message}`
              : "暂无同步错误，登录态与隐私权限正常。"}
          </p>
        </section>

        <div className="diagnostics-actions">
          <Button
            variant={syncError ? "primary" : "secondary"}
            onClick={onReauthorize}
          >
            重新授权
          </Button>
          <Button variant="secondary" onClick={onRetry}>
            重试同步
          </Button>
        </div>
        <p className="diagnostics-footnote">
          重新授权会打开库街区登录窗口；保留期与已读清理目前在本次打开期间生效。
        </p>
      </aside>
    </div>
  );
};
