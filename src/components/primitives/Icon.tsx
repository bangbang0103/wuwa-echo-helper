import React from "react";
import type { LucideIcon } from "lucide-react";

export type IconSize = "sm" | "md" | "lg";

export interface IconProps {
  as: LucideIcon;
  size?: IconSize;
  className?: string;
}

/** 细线图标：尺寸来自密度 token，线宽全局一致。 */
export const Icon: React.FC<IconProps> = ({ as: Glyph, size = "md", className }) => (
  <Glyph
    className={["icon", className].filter(Boolean).join(" ")}
    data-size={size}
    strokeWidth={1.4}
    aria-hidden="true"
    focusable="false"
  />
);
