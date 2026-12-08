import React from "react";
import { Kbd } from "../primitives/Kbd";

export interface HotkeyHintProps {
  keyLabel: string;
  label: string;
  active?: boolean;
}

/** 热键提示：只提示，不承载操作。 */
export const HotkeyHint: React.FC<HotkeyHintProps> = ({
  keyLabel,
  label,
  active = false,
}) => (
  <span className="hotkey-hint" data-active={active ? "true" : undefined}>
    <Kbd>{keyLabel}</Kbd>
    <span>{label}</span>
  </span>
);
