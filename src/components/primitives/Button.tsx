import React from "react";
import type { LucideIcon } from "lucide-react";
import { Icon } from "./Icon";

export type ButtonVariant = "primary" | "secondary" | "ghost" | "danger";

export interface ButtonProps {
  variant?: ButtonVariant;
  size?: "md" | "sm";
  icon?: LucideIcon;
  iconOnly?: boolean;
  children?: React.ReactNode;
  onClick?: React.MouseEventHandler<HTMLButtonElement>;
  disabled?: boolean;
  type?: "button" | "submit";
  className?: string;
  ariaLabel?: string;
  ariaExpanded?: boolean;
  ariaHaspopup?: "menu" | "listbox" | "dialog";
  title?: string;
}

/** 按钮：每个操作区域原则上只保留一个主要按钮。 */
export const Button: React.FC<ButtonProps> = ({
  variant = "secondary",
  size = "md",
  icon,
  iconOnly = false,
  children,
  onClick,
  disabled = false,
  type = "button",
  className,
  ariaLabel,
  ariaExpanded,
  ariaHaspopup,
  title,
}) => (
  <button
    type={type}
    className={[
      "btn",
      `btn--${variant}`,
      size === "sm" ? "btn--sm" : "",
      iconOnly ? "btn--icon-only" : "",
      className ?? "",
    ]
      .filter(Boolean)
      .join(" ")}
    onClick={onClick}
    disabled={disabled}
    aria-label={ariaLabel}
    aria-expanded={ariaExpanded}
    aria-haspopup={ariaHaspopup}
    title={title}
  >
    {icon ? (
      <span className="btn__icon">
        <Icon as={icon} size="sm" />
      </span>
    ) : null}
    {iconOnly ? null : children}
  </button>
);
