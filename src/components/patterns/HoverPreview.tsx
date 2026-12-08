import React, {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";
import { Kbd } from "../primitives/Kbd";

export interface HoverPreviewProps {
  preview: React.ReactNode;
  children: React.ReactNode;
  onReset?: () => void;
  className?: string;
}

interface Position {
  x: number;
  y: number;
  side: "right" | "left";
}

interface ActivePreview {
  id: object;
  close: () => void;
}

/** 同一列表同时只保留一个悬浮预览。 */
let activePreview: ActivePreview | null = null;

function viewportMargin(): number {
  if (typeof window === "undefined") return 8;
  const raw = window
    .getComputedStyle(document.documentElement)
    .getPropertyValue("--space-2")
    .trim();
  const parsed = Number.parseFloat(raw);
  return Number.isFinite(parsed) ? parsed : 8;
}

function isTextEntryTarget(target: EventTarget | null): boolean {
  const element = target as HTMLElement | null;
  if (!element) return false;
  if (element.isContentEditable) return true;
  if (element instanceof HTMLTextAreaElement) return true;
  if (element instanceof HTMLSelectElement) return true;
  if (element instanceof HTMLInputElement) {
    const type = element.type.toLowerCase();
    return ![
      "checkbox",
      "radio",
      "button",
      "submit",
      "reset",
      "range",
      "color",
      "file",
    ].includes(type);
  }
  return false;
}

/** 级联悬浮预览：可移入预览区，`0` 复位，Esc 关闭。 */
export const HoverPreview: React.FC<HoverPreviewProps> = ({
  preview,
  children,
  onReset,
  className,
}) => {
  const hostRef = useRef<HTMLDivElement>(null);
  const bubbleRef = useRef<HTMLDivElement>(null);
  const hideTimer = useRef<number | null>(null);
  const instanceId = useRef({});
  const [position, setPosition] = useState<Position | null>(null);

  const cancelHide = useCallback(() => {
    if (hideTimer.current !== null) {
      window.clearTimeout(hideTimer.current);
      hideTimer.current = null;
    }
  }, []);

  const closeNow = useCallback(() => {
    cancelHide();
    setPosition(null);
    if (activePreview?.id === instanceId.current) activePreview = null;
  }, [cancelHide]);

  const hide = useCallback(() => {
    cancelHide();
    hideTimer.current = window.setTimeout(() => {
      setPosition(null);
      hideTimer.current = null;
      if (activePreview?.id === instanceId.current) activePreview = null;
    }, 120);
  }, [cancelHide]);

  const show = useCallback(() => {
    cancelHide();
    if (activePreview && activePreview.id !== instanceId.current) {
      activePreview.close();
    }
    const host = hostRef.current;
    if (!host) return;
    activePreview = { id: instanceId.current, close: closeNow };
    const rect = host.getBoundingClientRect();
    const margin = viewportMargin();
    setPosition({
      x: rect.right + margin,
      y: rect.top,
      side: "right",
    });
  }, [cancelHide, closeNow]);

  useLayoutEffect(() => {
    const bubble = bubbleRef.current;
    const host = hostRef.current;
    if (!position || !bubble || !host) return;

    const margin = viewportMargin();
    const hostRect = host.getBoundingClientRect();
    const width = bubble.offsetWidth;
    const height = bubble.offsetHeight;
    const fitsRight = hostRect.right + margin + width <= window.innerWidth - margin;
    const fitsLeft = hostRect.left - margin - width >= margin;

    let side = position.side;
    let x = position.x;

    if (side === "right" && !fitsRight) {
      if (fitsLeft) {
        side = "left";
        x = hostRect.left - margin;
      } else {
        x = Math.max(margin, window.innerWidth - margin - width);
      }
    } else if (side === "left" && !fitsLeft) {
      if (fitsRight) {
        side = "right";
        x = hostRect.right + margin;
      } else {
        x = window.innerWidth - margin;
      }
    }

    const maxY = Math.max(margin, window.innerHeight - margin - height);
    const y = Math.min(Math.max(margin, position.y), maxY);

    if (
      side !== position.side ||
      Math.abs(x - position.x) > 0.5 ||
      Math.abs(y - position.y) > 0.5
    ) {
      setPosition({ x, y, side });
    }
  }, [position]);

  useEffect(() => {
    if (!position) return;
    const handleKey = (event: KeyboardEvent) => {
      if (isTextEntryTarget(event.target)) return;
      if (event.key === "Escape") {
        closeNow();
      } else if (event.key === "0" && onReset) {
        event.preventDefault();
        onReset();
      }
    };
    window.addEventListener("keydown", handleKey);
    return () => window.removeEventListener("keydown", handleKey);
  }, [closeNow, onReset, position]);

  useEffect(
    () => () => {
      if (hideTimer.current !== null) window.clearTimeout(hideTimer.current);
      if (activePreview?.id === instanceId.current) activePreview = null;
    },
    []
  );

  return (
    <div
      ref={hostRef}
      className={["hover-preview-host", className ?? ""]
        .filter(Boolean)
        .join(" ")}
      onMouseEnter={show}
      onMouseLeave={hide}
      onFocus={show}
      onBlur={(event) => {
        if (!hostRef.current?.contains(event.relatedTarget as Node | null)) {
          hide();
        }
      }}
    >
      {children}
      {position
        ? createPortal(
            <div
              ref={bubbleRef}
              className="hover-preview"
              data-side={position.side}
              style={{ left: position.x, top: position.y }}
              role="tooltip"
              onMouseEnter={cancelHide}
              onMouseLeave={hide}
            >
              {preview}
              {onReset ? (
                <span className="hover-preview__hint">
                  <Kbd>0</Kbd>
                  复位
                </span>
              ) : null}
            </div>,
            document.body
          )
        : null}
    </div>
  );
};
