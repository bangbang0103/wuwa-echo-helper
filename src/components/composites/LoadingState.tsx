import React from "react";
import { Text } from "../primitives/Text";

export interface LoadingStateProps {
  title: string;
  description: string;
  hint?: string;
  className?: string;
}

/** 加载状态：标题 + 阶段说明；不循环制造注意。 */
export const LoadingState: React.FC<LoadingStateProps> = ({
  title,
  description,
  hint,
  className,
}) => (
  <div
    className={["state-block", className ?? ""].filter(Boolean).join(" ")}
    role="status"
    aria-live="polite"
  >
    <Text as="h2" variant="section" className="state-block__title">
      {title}
    </Text>
    <Text as="p" variant="body" className="state-block__description">
      {description}
    </Text>
    {hint ? (
      <Text as="p" variant="meta" className="state-block__description">
        {hint}
      </Text>
    ) : null}
  </div>
);
