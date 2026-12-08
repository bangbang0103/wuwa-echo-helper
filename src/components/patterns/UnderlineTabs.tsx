import React, { useRef, type CSSProperties } from "react";

export interface UnderlineTabItem {
  id: string;
  label: string;
}

export interface UnderlineTabsProps {
  items: UnderlineTabItem[];
  value: string;
  onChange: (id: string) => void;
  panelId: string;
  ariaLabel: string;
  className?: string;
}

/** 底线选项卡：两端齐平细线 + 菱形节点指示；支持左右方向键 / Home / End。 */
export const UnderlineTabs: React.FC<UnderlineTabsProps> = ({
  items,
  value,
  onChange,
  panelId,
  ariaLabel,
  className,
}) => {
  const tabRefs = useRef<Record<string, HTMLButtonElement | null>>({});
  const activeIndex = Math.max(
    0,
    items.findIndex((item) => item.id === value)
  );

  const select = (index: number) => {
    const item = items[index];
    if (!item) return;
    onChange(item.id);
    window.requestAnimationFrame(() => tabRefs.current[item.id]?.focus());
  };

  const handleKeyDown = (
    event: React.KeyboardEvent<HTMLButtonElement>,
    index: number
  ) => {
    if (event.key === "ArrowRight") {
      event.preventDefault();
      select((index + 1) % items.length);
    } else if (event.key === "ArrowLeft") {
      event.preventDefault();
      select((index - 1 + items.length) % items.length);
    } else if (event.key === "Home") {
      event.preventDefault();
      select(0);
    } else if (event.key === "End") {
      event.preventDefault();
      select(items.length - 1);
    }
  };

  const style = {
    "--tab-count": items.length,
    "--tab-index": activeIndex,
  } as CSSProperties;

  return (
    <div
      className={["underline-tabs", className ?? ""].filter(Boolean).join(" ")}
      role="tablist"
      aria-label={ariaLabel}
      style={style}
    >
      {items.map((item, index) => {
        const selected = item.id === value;
        return (
          <button
            key={item.id}
            ref={(node) => {
              tabRefs.current[item.id] = node;
            }}
            type="button"
            role="tab"
            id={`${panelId}-tab-${item.id}`}
            aria-controls={panelId}
            aria-selected={selected}
            tabIndex={selected ? 0 : -1}
            className="underline-tabs__tab"
            onClick={() => onChange(item.id)}
            onKeyDown={(event) => handleKeyDown(event, index)}
          >
            {item.label}
          </button>
        );
      })}
      <span className="underline-tabs__indicator" aria-hidden="true">
        <span className="underline-tabs__node" />
      </span>
    </div>
  );
};
