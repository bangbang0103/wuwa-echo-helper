import React from "react";
import type { RosterCharacter } from "../../types";
import { TopBar, type SyncView } from "./TopBar";
import { NavRail, type PageId } from "./NavRail";

export interface AppShellProps {
  page: PageId;
  title: string;
  back?: { label: string; onClick: () => void };
  onNavigate: (page: PageId) => void;
  characters: RosterCharacter[];
  trainingCharacterId: string | null;
  onTrainingChange: (characterId: string) => void;
  sync: SyncView;
  onOpenSettings: () => void;
  navDisabled?: boolean;
  notice?: React.ReactNode;
  statusText: string;
  statusNote?: string;
  children: React.ReactNode;
}

/** 主面板外壳：NavRail + TopBar + 内容区 + 状态条。 */
export const AppShell: React.FC<AppShellProps> = ({
  page,
  title,
  back,
  onNavigate,
  characters,
  trainingCharacterId,
  onTrainingChange,
  sync,
  onOpenSettings,
  navDisabled = false,
  notice,
  statusText,
  statusNote,
  children,
}) => (
  <div className="app-shell" data-density="panel">
    <NavRail active={page} onNavigate={onNavigate} disabled={navDisabled} />
    <div className="app-shell__main">
      <TopBar
        title={title}
        back={back}
        characters={characters}
        trainingCharacterId={trainingCharacterId}
        onTrainingChange={onTrainingChange}
        sync={sync}
        onOpenSettings={onOpenSettings}
      />
      {notice ? <div className="app-shell__notice">{notice}</div> : null}
      <main className="app-shell__content">{children}</main>
      <footer className="app-shell__status">
        <span className="app-shell__status-text">{statusText}</span>
        <span className="app-shell__status-spacer" />
        {statusNote ? (
          <span className="app-shell__status-note">{statusNote}</span>
        ) : null}
      </footer>
    </div>
  </div>
);
