import React from "react";
import type { SubstatItem } from "../../types";
import { SubstatRow } from "./SubstatRow";

export interface HudSubstatsProps {
  substats: SubstatItem[];
}

/** HUD 词条档位：1–5 条按实际条数排布，空档由 TierTrack 呈现。 */
export const HudSubstats: React.FC<HudSubstatsProps> = ({ substats }) => (
  <section className="hud-substats" aria-label="副词条档位">
    <div className="hud-section-title">
      <span>词条档位</span>
      <span>{substats.length} / 5 条</span>
    </div>
    {substats.length > 0 ? (
      <div className="hud-substats__rows">
        {substats.map((substat, index) => (
          <SubstatRow
            key={`${substat.label}-${index}`}
            substat={substat}
          />
        ))}
      </div>
    ) : (
      <p className="hud-empty">尚未识别到副词条。</p>
    )}
  </section>
);
