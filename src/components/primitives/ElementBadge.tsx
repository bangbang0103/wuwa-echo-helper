import React, { useEffect, useState, type CSSProperties } from "react";
import { colorForElement } from "../../types";

export interface ElementBadgeProps {
  element: string;
  iconUrl?: string | null;
  className?: string;
}

/** 元素图标 + 名称：元素语义色的唯一出口。 */
export const ElementBadge: React.FC<ElementBadgeProps> = ({
  element,
  iconUrl,
  className,
}) => {
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setFailed(false);
  }, [iconUrl]);

  const style = { "--element-color": colorForElement(element) } as CSSProperties;
  const showIcon = Boolean(iconUrl) && !failed;

  return (
    <span
      className={["element-badge", className ?? ""].filter(Boolean).join(" ")}
      style={style}
    >
      {showIcon ? (
        <img
          className="element-badge__icon"
          src={iconUrl ?? undefined}
          alt=""
          onError={() => setFailed(true)}
        />
      ) : (
        <span className="element-badge__mark" aria-hidden="true" />
      )}
      <span>{element}</span>
    </span>
  );
};
