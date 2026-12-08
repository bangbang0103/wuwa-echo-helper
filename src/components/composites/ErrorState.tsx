import React from "react";
import { TriangleAlert } from "lucide-react";
import type { LucideIcon } from "lucide-react";
import { Icon } from "../primitives/Icon";
import { Text } from "../primitives/Text";

export interface ErrorStateProps {
  title: string;
  description: string;
  icon?: LucideIcon;
  actions?: React.ReactNode;
  className?: string;
}

/** 错误状态：明确说明问题与恢复方式。 */
export const ErrorState: React.FC<ErrorStateProps> = ({
  title,
  description,
  icon = TriangleAlert,
  actions,
  className,
}) => (
  <div
    className={["state-block", "state-block--inline-icon", className ?? ""].filter(Boolean).join(" ")}
    role="alert"
  >
    <span className="state-block__icon state-block__icon--danger">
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
