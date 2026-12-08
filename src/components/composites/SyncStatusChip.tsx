import React from "react";

export type SyncState =
  | "connecting"
  | "ready"
  | "syncing"
  | "failed"
  | "warning";

export interface SyncStatusChipProps {
  state: SyncState;
  label: string;
  className?: string;
}

/** 状态点 + 上次同步时间 + 进度；文字与颜色同时表达状态。 */
export const SyncStatusChip: React.FC<SyncStatusChipProps> = ({
  state,
  label,
  className,
}) => (
  <span
    className={["sync-chip", `sync-chip--${state}`, className ?? ""]
      .filter(Boolean)
      .join(" ")}
    role="status"
  >
    <span className="sync-chip__dot" aria-hidden="true" />
    <span>{label}</span>
  </span>
);
