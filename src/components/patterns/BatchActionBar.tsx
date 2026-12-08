import React from "react";
import { RotateCcw, Trash2 } from "lucide-react";
import { Button } from "../primitives/Button";
import { Icon } from "../primitives/Icon";

export interface BatchActionBarProps {
  count: number;
  note: string;
  onUndo: () => void;
}

/** 批量操作结果条：明确件数并保留撤销入口。 */
export const BatchActionBar: React.FC<BatchActionBarProps> = ({
  count,
  note,
  onUndo,
}) => (
  <div className="batch-bar" role="status">
    <span className="batch-bar__icon">
      <Icon as={Trash2} size="sm" />
    </span>
    <span className="batch-bar__text">
      已清理 <b className="num">{count}</b> 件声骸 · {note}
    </span>
    <Button variant="secondary" size="sm" icon={RotateCcw} onClick={onUndo}>
      撤销
    </Button>
  </div>
);
