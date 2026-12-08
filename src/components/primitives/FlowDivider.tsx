import React, { useEffect, useState } from "react";

export interface FlowDividerProps {
  /** 值变化时重放一次扫过反馈，不循环。 */
  token?: string | number;
  className?: string;
}

/** 一次性细线扫过：用于评分或槽位更新反馈。 */
export const FlowDivider: React.FC<FlowDividerProps> = ({
  token,
  className,
}) => {
  const [run, setRun] = useState(0);

  useEffect(() => {
    setRun((value) => value + 1);
  }, [token]);

  return (
    <div
      className={["flow-divider", className ?? ""].filter(Boolean).join(" ")}
      aria-hidden="true"
    >
      <span key={run} className="flow-divider__scan" />
    </div>
  );
};
