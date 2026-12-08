import React from "react";
import { HotkeyHint } from "../patterns/HotkeyHint";

export interface HudUnlockStateProps {
  unlocked: boolean;
}

/** 解锁只增强边缘与焦点提示，不播放循环闪烁。 */
export const HudUnlockState: React.FC<HudUnlockStateProps> = ({
  unlocked,
}) => (
  <footer className="hud-footer">
    <HotkeyHint
      keyLabel="Alt"
      label={unlocked ? "已解锁 · 松开恢复穿透" : "临时解锁"}
      active={unlocked}
    />
    <span className="hud-footer__note">
      {unlocked ? "仅增强边缘与焦点，不打断游戏" : "默认穿透 · 无焦点"}
    </span>
  </footer>
);
