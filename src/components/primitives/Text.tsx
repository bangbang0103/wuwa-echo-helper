import React from "react";

export type TextVariant =
  | "body"
  | "body-lg"
  | "page"
  | "section"
  | "meta"
  | "micro"
  | "metric";

export type TextTone =
  | "primary"
  | "secondary"
  | "muted"
  | "focus"
  | "success"
  | "warning"
  | "danger";

export interface TextProps extends React.HTMLAttributes<HTMLElement> {
  as?: React.ElementType;
  variant?: TextVariant;
  tone?: TextTone;
  truncate?: boolean;
}

const variantClass: Record<TextVariant, string> = {
  body: "text",
  "body-lg": "text text--body-lg",
  page: "text text--page",
  section: "text text--section",
  meta: "text text--meta",
  micro: "text text--micro",
  metric: "text text--metric",
};

/** 文本：字号只在 L0 定义；截断默认携带 data-truncate 供 Tooltip 判断。 */
export const Text: React.FC<TextProps> = ({
  as = "span",
  variant = "body",
  tone,
  truncate = false,
  className,
  children,
  ...rest
}) => {
  const Component = as as React.ElementType;
  return (
    <Component
      {...rest}
      data-truncate={truncate ? "true" : undefined}
      className={[
        variantClass[variant],
        tone ? `tone--${tone}` : "",
        truncate ? "truncate" : "",
        className ?? "",
      ]
        .filter(Boolean)
        .join(" ")}
    >
      {children}
    </Component>
  );
};
