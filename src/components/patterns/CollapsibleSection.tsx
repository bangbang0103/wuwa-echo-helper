import React from "react";
import { ChevronRight } from "lucide-react";
import { Icon } from "../primitives/Icon";

export interface CollapsibleSectionProps {
  title: string;
  meta?: string;
  defaultOpen?: boolean;
  className?: string;
  children: React.ReactNode;
}

/** 默认折叠的区段；展开状态由原生 details 承载。 */
export const CollapsibleSection: React.FC<CollapsibleSectionProps> = ({
  title,
  meta,
  defaultOpen = false,
  className,
  children,
}) => (
  <details
    className={["collapsible", className ?? ""].filter(Boolean).join(" ")}
    open={defaultOpen}
  >
    <summary className="collapsible__summary">
      <span className="collapsible__chevron">
        <Icon as={ChevronRight} size="sm" />
      </span>
      <span className="collapsible__title">{title}</span>
      {meta ? <span className="collapsible__meta">{meta}</span> : null}
    </summary>
    <div className="collapsible__body">{children}</div>
  </details>
);
