import React, {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";

export type TooltipPlacement = "top" | "bottom" | "right";

export interface TooltipProps {
  label: string;
  placement?: TooltipPlacement;
  /** 只在内容被省略号截断时显示，避免完整文本重复提示。 */
  whenTruncated?: boolean;
  block?: boolean;
  /** 下拉菜单展开等场景下临时抑制提示。 */
  disabled?: boolean;
  children: React.ReactNode;
}

type TooltipAlign = "center" | "right";

interface Position {
  x: number;
  y: number;
  placement: TooltipPlacement;
  align: TooltipAlign;
}

const viewportMargin = () => {
  if (typeof window === "undefined") return 8;
  const raw = window
    .getComputedStyle(document.documentElement)
    .getPropertyValue("--space-2")
    .trim();
  const parsed = Number.parseFloat(raw);
  return Number.isFinite(parsed) ? parsed : 8;
};

/** 辅助提示：不承载必需信息的唯一表达；水平方向按视口钳制。 */
export const Tooltip: React.FC<TooltipProps> = ({
  label,
  placement = "top",
  whenTruncated = false,
  block = false,
  disabled = false,
  children,
}) => {
  const hostRef = useRef<HTMLSpanElement>(null);
  const bubbleRef = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState<Position | null>(null);

  const show = useCallback(() => {
    if (disabled) return;
    const host = hostRef.current;
    if (!host) return;

    if (whenTruncated) {
      const target =
        host.querySelector<HTMLElement>("[data-truncate]") ??
        (host.firstElementChild as HTMLElement | null);
      if (
        !target ||
        (target.scrollWidth <= target.clientWidth + 1 &&
          target.scrollHeight <= target.clientHeight + 1)
      ) {
        return;
      }
    }

    const rect = host.getBoundingClientRect();
    if (placement === "right") {
      setPosition({
        x: rect.right,
        y: rect.top + rect.height / 2,
        placement,
        align: "center",
      });
    } else if (placement === "bottom") {
      setPosition({
        x: rect.left + rect.width / 2,
        y: rect.bottom,
        placement,
        align: "center",
      });
    } else {
      setPosition({
        x: rect.left + rect.width / 2,
        y: rect.top,
        placement,
        align: "center",
      });
    }
  }, [disabled, placement, whenTruncated]);

  const hide = useCallback(() => setPosition(null), []);

  useEffect(() => {
    if (disabled) setPosition(null);
  }, [disabled]);

  // 挂载后测量实际宽度：右缘溢出时改为右对齐，否则居中钳制在视口内。
  useLayoutEffect(() => {
    const bubble = bubbleRef.current;
    const host = hostRef.current;
    if (!position || !bubble || !host || position.placement === "right") {
      return;
    }

    const margin = viewportMargin();
    const width = bubble.getBoundingClientRect().width;
    const viewportWidth = window.innerWidth;
    let align: TooltipAlign = "center";
    let x = position.x;

    if (position.x + width / 2 > viewportWidth - margin) {
      align = "right";
      x = Math.min(
        host.getBoundingClientRect().right,
        viewportWidth - margin
      );
    } else {
      const min = margin + width / 2;
      const max = viewportWidth - margin - width / 2;
      x = Math.min(Math.max(position.x, min), Math.max(min, max));
    }

    if (
      align !== position.align ||
      Math.abs(x - position.x) > 0.5
    ) {
      setPosition({ ...position, x, align });
    }
  }, [position]);

  return (
    <>
      <span
        ref={hostRef}
        className={
          block ? "tooltip-host tooltip-host--block" : "tooltip-host"
        }
        onMouseEnter={show}
        onMouseLeave={hide}
        onFocus={show}
        onBlur={hide}
        onKeyDown={(event) => {
          if (event.key === "Escape") hide();
        }}
      >
        {children}
      </span>
      {position
        ? createPortal(
            <div
              ref={bubbleRef}
              role="tooltip"
              className="tooltip"
              data-placement={position.placement}
              data-align={position.align}
              style={{ left: position.x, top: position.y }}
            >
              {label}
            </div>,
            document.body
          )
        : null}
    </>
  );
};
