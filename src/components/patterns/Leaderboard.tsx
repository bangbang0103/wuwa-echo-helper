import React from "react";

export interface LeaderboardProps {
  title: string;
  note: string;
  emptyLabel: string;
  children?: React.ReactNode;
}

/** 榜单模式：RankRow 列表 + 标题 + 排序说明。 */
export const Leaderboard: React.FC<LeaderboardProps> = ({
  title,
  note,
  emptyLabel,
  children,
}) => {
  const hasRows = React.Children.count(children) > 0;

  return (
    <section className="leaderboard" aria-label={title}>
      <div className="leaderboard__head">
        <h3 className="leaderboard__title">{title}</h3>
        <span className="leaderboard__note">{note}</span>
      </div>
      {hasRows ? children : <p className="leaderboard__empty">{emptyLabel}</p>}
    </section>
  );
};
