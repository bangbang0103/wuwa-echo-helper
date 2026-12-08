import React from "react";

export interface KbdProps {
  children: React.ReactNode;
  className?: string;
}

/** 热键提示：只提示，不承载操作。 */
export const Kbd: React.FC<KbdProps> = ({ children, className }) => (
  <kbd className={["kbd", className].filter(Boolean).join(" ")}>{children}</kbd>
);
