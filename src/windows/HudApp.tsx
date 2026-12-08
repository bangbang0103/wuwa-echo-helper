import React, { useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, isTauriEnvironment } from "../api";
import type { HudState } from "../types";
import { HudSummary } from "../components/composites/HudSummary";
import { HudSubstats } from "../components/composites/HudSubstats";
import { HudBuffDrawer } from "../components/composites/HudBuffDrawer";
import { HudContext } from "../components/composites/HudContext";
import { HudUnlockState } from "../components/composites/HudUnlockState";

// TODO(backend): 窗口穿透、无焦点与 Alt 临时解锁由 Rust 窗口层完成；
// 本组件只在页面内维护视觉解锁态。
// TODO(backend): 需要后端下发 mode（角色 / 声骸 / 背包 / 其他）、未满级孔位、
// 双暴概率、Buff 加成项与同 Cost 替换对比；前端字段缺失时降级显示。
export const HudApp: React.FC = () => {
  const [hud, setHud] = useState<HudState | null>(null);
  const [altHeld, setAltHeld] = useState(false);
  const [enabledBuffs, setEnabledBuffs] = useState<Record<string, boolean>>({});

  useEffect(() => {
    document.documentElement.classList.add("transparent-window");
    document.body.classList.add("transparent-window");
    api.getHudState().then(setHud).catch(() => {});
    let unlisten: (() => void) | undefined;
    if (isTauriEnvironment()) {
      listen<HudState>("hud-updated", (event) => {
        setHud(event.payload);
      })
        .then((stop) => {
          unlisten = stop;
        })
        .catch(() => {});
    }
    return () => {
      document.documentElement.classList.remove("transparent-window");
      document.body.classList.remove("transparent-window");
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    const handleDown = (event: KeyboardEvent) => {
      if (event.key !== "Alt") return;
      event.preventDefault();
      setAltHeld(true);
    };
    const handleUp = (event: KeyboardEvent) => {
      if (event.key === "Alt") setAltHeld(false);
    };
    const handleBlur = () => setAltHeld(false);
    window.addEventListener("keydown", handleDown);
    window.addEventListener("keyup", handleUp);
    window.addEventListener("blur", handleBlur);
    return () => {
      window.removeEventListener("keydown", handleDown);
      window.removeEventListener("keyup", handleUp);
      window.removeEventListener("blur", handleBlur);
    };
  }, []);

  const buffItems = hud?.buffItems ?? [];
  const buffKey = `${hud?.echoName ?? ""}|${hud?.characterName ?? ""}`;

  useEffect(() => {
    const next: Record<string, boolean> = {};
    buffItems.forEach((item) => {
      next[item.id] = item.enabledByDefault !== false;
    });
    setEnabledBuffs(next);
    // Reset only when the detected echo/character changes, not on every event.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [buffKey]);

  const buffDelta = useMemo(() => {
    // 基准分已经按默认 Buff 计算；只展示相对默认勾选状态的试算差值。
    const defaultDelta = buffItems.reduce(
      (total, item) =>
        total + (item.enabledByDefault !== false ? item.scoreDelta : 0),
      0
    );
    const activeDelta = buffItems.reduce(
      (total, item) =>
        total + (enabledBuffs[item.id] !== false ? item.scoreDelta : 0),
      0
    );
    return activeDelta - defaultDelta;
  }, [buffItems, enabledBuffs]);

  const unlocked = altHeld || Boolean(hud?.overlayUnlocked);

  const toggleBuff = (id: string, checked: boolean) => {
    setEnabledBuffs((previous) => ({ ...previous, [id]: checked }));
  };

  if (!hud || !hud.hasDetection) {
    return <div className="hud-hidden" aria-hidden="true" />;
  }

  if (hud.mode === "other") {
    return <div className="hud-hidden" aria-hidden="true" />;
  }

  return (
    <div className="hud-app" data-density="hud">
      <div
        className="hud-shell"
        data-unlocked={unlocked ? "true" : "false"}
        role="region"
        aria-label="声骸实时评分"
      >
        <HudSummary hud={hud} buffDelta={buffDelta} />
        <HudSubstats substats={hud.substats} />
        <HudBuffDrawer
          items={buffItems}
          enabled={enabledBuffs}
          onToggle={toggleBuff}
          buffDelta={buffDelta}
        />
        <HudContext
          hud={hud}
          onOpenDashboard={() => void api.openDashboardWindow()}
        />
        <HudUnlockState unlocked={unlocked} />
      </div>
    </div>
  );
};
