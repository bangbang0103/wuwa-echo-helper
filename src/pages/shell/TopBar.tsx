import React, { useEffect, useRef, useState } from "react";
import { ArrowLeft, Check, ChevronDown, Settings } from "lucide-react";
import { compareByPersonalPower, formatPower, type RosterCharacter } from "../../types";
import { Avatar } from "../../components/primitives/Avatar";
import { Button } from "../../components/primitives/Button";
import { Icon } from "../../components/primitives/Icon";
import { Kbd } from "../../components/primitives/Kbd";
import { Num } from "../../components/primitives/Num";
import { Tooltip } from "../../components/primitives/Tooltip";
import { SyncStatusChip, type SyncState } from "../../components/composites/SyncStatusChip";

export interface SyncView {
  state: SyncState;
  label: string;
  title?: string;
}

export interface TopBarProps {
  title: string;
  back?: { label: string; onClick: () => void };
  characters: RosterCharacter[];
  trainingCharacterId: string | null;
  onTrainingChange: (characterId: string) => void;
  sync: SyncView;
  onOpenSettings: () => void;
}

/** 顶栏只保留：页面标题、培养角色选择器、同步状态、热键、设置入口。 */
export const TopBar: React.FC<TopBarProps> = ({
  title,
  back,
  characters,
  trainingCharacterId,
  onTrainingChange,
  sync,
  onOpenSettings,
}) => {
  const [open, setOpen] = useState(false);
  const rootRef = useRef<HTMLDivElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const focusOnOpen = useRef(false);
  const sorted = [...characters].sort(compareByPersonalPower);
  const selected =
    sorted.find((character) => character.characterId === trainingCharacterId) ??
    sorted[0] ??
    null;

  useEffect(() => {
    if (!open) return;

    const handlePointer = (event: MouseEvent) => {
      if (!rootRef.current?.contains(event.target as Node)) setOpen(false);
    };
    const handleKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setOpen(false);
        window.requestAnimationFrame(() => triggerRef.current?.focus());
      }
    };

    document.addEventListener("mousedown", handlePointer);
    document.addEventListener("keydown", handleKey);
    return () => {
      document.removeEventListener("mousedown", handlePointer);
      document.removeEventListener("keydown", handleKey);
    };
  }, [open]);

  useEffect(() => {
    if (!open || !focusOnOpen.current) return;
    focusOnOpen.current = false;
    const options = Array.from(
      menuRef.current?.querySelectorAll<HTMLButtonElement>("[role='option']") ?? []
    );
    const selectedIndex = options.findIndex(
      (option) => option.getAttribute("aria-selected") === "true"
    );
    (options[selectedIndex >= 0 ? selectedIndex : 0] ?? options[0])?.focus();
  }, [open]);

  const focusTrigger = () => {
    window.requestAnimationFrame(() => triggerRef.current?.focus());
  };

  const selectCharacter = (characterId: string) => {
    onTrainingChange(characterId);
    setOpen(false);
    focusTrigger();
  };

  const handleMenuKey = (event: React.KeyboardEvent<HTMLDivElement>) => {
    const options = Array.from(
      menuRef.current?.querySelectorAll<HTMLButtonElement>("[role='option']") ?? []
    );
    if (options.length === 0) return;
    const index = options.indexOf(document.activeElement as HTMLButtonElement);

    if (event.key === "ArrowDown") {
      event.preventDefault();
      options[(index + 1 + options.length) % options.length]?.focus();
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      options[(index - 1 + options.length) % options.length]?.focus();
    } else if (event.key === "Home") {
      event.preventDefault();
      options[0]?.focus();
    } else if (event.key === "End") {
      event.preventDefault();
      options[options.length - 1]?.focus();
    }
  };

  return (
    <header className="topbar">
      <h1 className="topbar__title">{title}</h1>
      {back ? (
        <Button
          variant="secondary"
          size="sm"
          icon={ArrowLeft}
          onClick={back.onClick}
        >
          {back.label}
        </Button>
      ) : null}
      <span className="topbar__spacer" />
      <div className="topbar__tools">
        <div
          className="training-select"
          ref={rootRef}
          onBlur={(event) => {
            if (!open) return;
            const next = event.relatedTarget as Node | null;
            if (!next || !rootRef.current?.contains(next)) setOpen(false);
          }}
        >
          <Tooltip
            label="选择培养角色，切换后总览与 HUD 同步"
            placement="bottom"
            disabled={open}
          >
            <button
              type="button"
              ref={triggerRef}
              className="training-select__trigger"
              aria-haspopup="listbox"
              aria-expanded={open}
              aria-label={
                selected ? `培养角色：${selected.name}` : "培养角色：暂无角色"
              }
              disabled={sorted.length === 0}
              onClick={() => setOpen((value) => !value)}
              onKeyDown={(event) => {
                if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
                event.preventDefault();
                if (!open) {
                  focusOnOpen.current = true;
                  setOpen(true);
                  return;
                }
                const options = Array.from(
                  menuRef.current?.querySelectorAll<HTMLButtonElement>(
                    "[role='option']"
                  ) ?? []
                );
                const target =
                  event.key === "ArrowDown"
                    ? options[0]
                    : options[options.length - 1];
                target?.focus();
              }}
            >
              <Avatar
                src={selected?.avatarUrl}
                name={selected?.name ?? "—"}
                size="sm"
              />
              <span className="training-select__label">培养角色</span>
              <span className="training-select__name">
                {selected?.name ?? "暂无角色"}
              </span>
              <Icon as={ChevronDown} size="sm" className="training-select__chevron" />
            </button>
          </Tooltip>

          {open && sorted.length > 0 ? (
            <div
              className="training-select__menu"
              role="listbox"
              aria-label="培养角色"
              ref={menuRef}
              onKeyDown={handleMenuKey}
            >
              <p className="training-select__group">按个人战力排序</p>
              {sorted.map((character) => {
                const isSelected = character.characterId === selected?.characterId;
                return (
                  <button
                    key={character.characterId}
                    type="button"
                    role="option"
                    aria-selected={isSelected}
                    className="training-select__option"
                    onClick={() => selectCharacter(character.characterId)}
                  >
                    <Avatar src={character.avatarUrl} name={character.name} size="md" />
                    <span className="training-select__option-text">
                      <span className="training-select__option-name truncate">
                        {character.name}
                      </span>
                      <span className="training-select__option-meta">
                        <Num value={character.sequence} /> 链 · 战力{" "}
                        <Num value={formatPower(character)} />
                      </span>
                    </span>
                    {isSelected ? (
                      <span className="training-select__check">
                        <Icon as={Check} size="sm" />
                      </span>
                    ) : null}
                  </button>
                );
              })}
            </div>
          ) : null}
        </div>

        <Tooltip label={sync.title ?? sync.label} placement="bottom">
          <SyncStatusChip state={sync.state} label={sync.label} />
        </Tooltip>

        <Tooltip label="Alt + M 呼出 / 收起主面板" placement="bottom">
          <span className="topbar__kbd">
            <Kbd>Alt + M</Kbd>
          </span>
        </Tooltip>

        <Tooltip label="设置" placement="bottom">
          <Button
            variant="ghost"
            icon={Settings}
            iconOnly
            ariaLabel="设置"
            onClick={onOpenSettings}
          />
        </Tooltip>
      </div>
    </header>
  );
};
