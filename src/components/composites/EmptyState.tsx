import React from "react";
import type { LucideIcon } from "lucide-react";
import { Icon } from "../primitives/Icon";
import { Text } from "../primitives/Text";

export interface EmptyStateProps {
  icon: LucideIcon;
  title: string;
  description: string;
  actions?: React.ReactNode;
  className?: string;
}

/** 空状态：说明文字 + 可执行操作，不用插画填满页面。 */
export const EmptyState: React.FC<EmptyStateProps> = ({
  icon,
  title,
  description,
  actions,
  className,
}) => (
  <div
    className={["state-block", "state-block--inline-icon", className ?? ""].filter(Boolean).join(" ")}
    role="status"
  >
    <span className="state-block__icon">
      <Icon as={icon} size="lg" />
    </span>
    <Text as="h2" variant="section" className="state-block__title">
      {title}
    </Text>
    <Text as="p" variant="body" className="state-block__description">
      {description}
    </Text>
    {actions ? <div className="state-block__actions">{actions}</div> : null}
  </div>
);
