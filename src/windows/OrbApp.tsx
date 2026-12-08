import React, { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, isTauriEnvironment } from "../api";
import type { OrbState } from "../types";
import { Avatar } from "../components/primitives/Avatar";
import { GradeTag } from "../components/composites/GradeTag";
import { Num } from "../components/primitives/Num";

const DRAG_THRESHOLD = 3;
const BURST_DURATION = 900;

type PopSide = "left" | "right";

// TODO(backend): 悬浮球窗口仍需 Rust 扩为 320×200 画布（含 Pop 区域）、
// 提供工作区矩形 / 贴边吸附 / 真实 Pop 触发与新声骸字段。
// 当前以页面内 320×200 预览布局验证视觉，拖拽沿用既有命令。

export const OrbApp: React.FC = () => {
  const [orb, setOrb] = useState<OrbState | null>(null);
  const [bursting, setBursting] = useState(false);
  const [popSide, setPopSide] = useState<PopSide>("right");
  const [imageFailed, setImageFailed] = useState(false);
  const dragRef = useRef<{
    c0x: number;
    c0y: number;
    w0x: number | null;
    w0y: number | null;
    lastX: number | null;
    lastY: number | null;
    moved: boolean;
    active: boolean;
  } | null>(null);

  useEffect(() => {
    document.documentElement.classList.add("transparent-window");
    document.body.classList.add("transparent-window");
    api.getOrbState().then(setOrb).catch(() => {});
    let unlisten: (() => void) | undefined;
    if (isTauriEnvironment()) {
      listen<OrbState>("orb-updated", (event) => {
        setOrb(event.payload);
      })
        .then((stop) => {
          unlisten = stop;
        })
        .catch(() => {});
    }
    const clearDrag = () => {
      if (dragRef.current) {
        dragRef.current.active = false;
        dragRef.current = null;
      }
    };
    window.addEventListener("blur", clearDrag);
    return () => {
      window.removeEventListener("blur", clearDrag);
      document.documentElement.classList.remove("transparent-window");
      document.body.classList.remove("transparent-window");
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    if (!orb || orb.burstSeq <= 0) return;
    setBursting(true);
    const timer = window.setTimeout(() => setBursting(false), BURST_DURATION);
    return () => window.clearTimeout(timer);
  }, [orb?.burstSeq]);

  const popOpen = Boolean(orb?.popVisible && orb.latestEchoName);

  useEffect(() => {
    if (!popOpen) return;
    // TODO(backend): 使用真实工作区矩形与 orb 窗口位置计算贴边方向；
    // 当前以屏幕/窗口位置近似，Pop 在 320×200 画布内采用纵向避让。
    api
      .getOrbWindowPos()
      .then((position) => {
        const screenWidth =
          window.screen?.availWidth || window.screen?.width || 1280;
        const x = position?.[0] ?? window.screenX ?? 0;
        setPopSide(x < screenWidth / 2 ? "right" : "left");
      })
      .catch(() => setPopSide("right"));
  }, [popOpen]);

  const handleMouseDown = (event: React.MouseEvent) => {
    if (event.button !== 0 || popOpen) return;
    const state = {
      c0x: event.screenX,
      c0y: event.screenY,
      w0x: null as number | null,
      w0y: null as number | null,
      lastX: null as number | null,
      lastY: null as number | null,
      moved: false,
      active: true,
    };
    dragRef.current = state;
    api
      .getOrbWindowPos()
      .then((position) => {
        if (!position || !state.active || dragRef.current !== state) return;
        state.w0x = position[0];
        state.w0y = position[1];
      })
      .catch(() => {});
  };

  const handleMouseMove = (event: React.MouseEvent) => {
    const drag = dragRef.current;
    if (!drag || !drag.active) return;
    const dx = event.screenX - drag.c0x;
    const dy = event.screenY - drag.c0y;
    if (Math.abs(dx) > DRAG_THRESHOLD || Math.abs(dy) > DRAG_THRESHOLD) {
      drag.moved = true;
      if (drag.w0x !== null && drag.w0y !== null) {
        drag.lastX = Math.round(drag.w0x + dx);
        drag.lastY = Math.round(drag.w0y + dy);
        api.moveOrbWindow(drag.lastX, drag.lastY);
      }
    }
  };

  const handleMouseUp = (event: React.MouseEvent) => {
    if (event.button !== 0) return;
    const drag = dragRef.current;
    if (drag) drag.active = false;
    dragRef.current = null;
    if (drag && !drag.moved && !popOpen) {
      // 短按：只唤起主面板；不在普通点击时播放入库动效。
      void api.openDashboardWindow();
    } else if (drag && drag.moved && drag.lastX !== null && drag.lastY !== null) {
      const screenWidth = window.screen?.availWidth || window.innerWidth;
      const screenHeight = window.screen?.availHeight || window.innerHeight;
      const windowWidth = window.outerWidth || window.innerWidth;
      const windowHeight = window.outerHeight || window.innerHeight;
      const edge =
        Number.parseFloat(
          window
            .getComputedStyle(document.documentElement)
            .getPropertyValue("--orb-edge")
        ) || 8;
      // TODO(backend): 使用真实工作区矩形与 320×200 窗口尺寸计算贴边。
      const snappedX =
        drag.lastX + windowWidth / 2 < screenWidth / 2
          ? edge
          : Math.max(edge, screenWidth - windowWidth - edge);
      const snappedY = Math.min(
        Math.max(drag.lastY, edge),
        Math.max(edge, screenHeight - windowHeight - edge)
      );
      void api.moveOrbWindow(snappedX, snappedY);
    }
  };

  const openDashboard = () => {
    void api.openDashboardWindow();
  };

  useEffect(() => {
    setImageFailed(false);
  }, [orb?.avatarUrl, orb?.latestEchoIconUrl, bursting]);

  if (!orb) {
    return (
      <div className="orb-window" data-density="orb" aria-hidden="true" />
    );
  }

  const coreAvatar = orb.avatarUrl;
  const burstIcon = orb.latestEchoIconUrl ?? null;
  const centerIcon = bursting && burstIcon ? burstIcon : coreAvatar;
  const centerName =
    bursting && orb.latestEchoName ? orb.latestEchoName : "玩家";

  return (
    <div
      className="orb-window"
      data-density="orb"
      data-pop-side={popSide}
      data-paused={orb.overlaysVisible || popOpen ? "true" : "false"}
      data-bursting={bursting ? "true" : "false"}
    >
      {popOpen && orb ? <OrbPop orb={orb} onOpen={openDashboard} /> : null}

      <div
        className="orb-core"
        onMouseDown={handleMouseDown}
        onMouseMove={handleMouseMove}
        onMouseUp={handleMouseUp}
        onContextMenu={(event) => {
          event.preventDefault();
          openDashboard();
        }}
        role="button"
        tabIndex={0}
        aria-label="悬浮球：短按打开主面板，拖动调整位置"
        onKeyDown={(event) => {
          if (event.key === "Enter" || event.key === " ") {
            event.preventDefault();
            openDashboard();
          }
        }}
      >
        <OrbRings />
        {bursting ? <OrbBurst burstSeq={orb.burstSeq} /> : null}
        <span className="orb-core__avatar">
          {centerIcon && !imageFailed ? (
            <img
              src={centerIcon}
              alt=""
              draggable={false}
              onError={() => setImageFailed(true)}
            />
          ) : (
            <span className="orb-core__fallback">{centerName.slice(0, 1)}</span>
          )}
        </span>
        {orb.isSyncing ? <span className="orb-syncing" role="status" aria-label="同步中" /> : null}
      </div>
    </div>
  );
};

interface OrbPopProps {
  orb: OrbState;
  onOpen: () => void;
}

const OrbPop: React.FC<OrbPopProps> = ({ orb, onOpen }) => (
  <button
    type="button"
    className="orb-pop"
    onClick={onOpen}
    aria-label={`新声骸入库：${orb.latestEchoName ?? "声骸"}，查看主面板`}
  >
    <Avatar
      src={orb.latestEchoIconUrl}
      name={orb.latestEchoName ?? "声骸"}
      size="lg"
    />
    <span className="orb-pop__text">
      <b>新声骸入库</b>
      <span className="orb-pop__name" title={orb.latestEchoName ?? undefined}>
        {orb.latestEchoName}
      </span>
      <span className="orb-pop__meta">全角色最高评分</span>
    </span>
    <span className="orb-pop__score">
      <Num value={orb.latestScore ?? "—"} />
      {orb.latestGrade ? <GradeTag grade={orb.latestGrade} /> : null}
    </span>
  </button>
);

const OrbBurst: React.FC<{ burstSeq: number }> = ({ burstSeq }) => (
  <span className="orb-burst" key={burstSeq} aria-hidden="true">
    <span className="orb-burst__ripple orb-burst__ripple--one" />
    <span className="orb-burst__ripple orb-burst__ripple--two" />
  </span>
);

/** 多层慢速金线；游戏内 overlaysVisible 时暂停，reduced-motion 下不旋转。 */
const OrbRings: React.FC = () => (
  <svg className="orb-rings" viewBox="0 0 124 124" aria-hidden="true">
    <g className="orb-rings__group orb-rings__group--outer">
      <circle
        cx="62"
        cy="62"
        r="54"
        fill="none"
        stroke="var(--tier-gold)"
        strokeWidth="1"
        strokeDasharray="78 42"
        opacity="0.55"
      />
      <circle
        cx="62"
        cy="62"
        r="49"
        fill="none"
        stroke="var(--tier-gold)"
        strokeWidth="0.8"
        strokeDasharray="32 58"
        opacity="0.35"
      />
    </g>
    <g className="orb-rings__group orb-rings__group--inner">
      <ellipse
        cx="62"
        cy="62"
        rx="44"
        ry="37"
        fill="none"
        stroke="var(--tier-gold)"
        strokeWidth="1.2"
        strokeDasharray="64 36"
        opacity="0.6"
        transform="rotate(-26 62 62)"
      />
      <ellipse
        cx="62"
        cy="62"
        rx="38"
        ry="45"
        fill="none"
        stroke="var(--tier-gold)"
        strokeWidth="0.8"
        strokeDasharray="22 44"
        opacity="0.4"
        transform="rotate(38 62 62)"
      />
    </g>
  </svg>
);
