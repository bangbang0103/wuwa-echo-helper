import React from "react";

export interface GradeTagProps {
  grade: string;
  className?: string;
}

type GradeTone = "gold" | "purple" | "blue" | "muted";

function toneForGrade(grade: string): GradeTone {
  if (grade.startsWith("ACE") || grade.startsWith("S")) return "gold";
  if (grade.startsWith("A")) return "purple";
  if (grade.startsWith("B")) return "blue";
  return "muted";
}

/** 评级标签：颜色不是唯一表达，字母始终可读。 */
export const GradeTag: React.FC<GradeTagProps> = ({ grade, className }) => (
  <span
    className={[
      "grade-tag",
      `grade-tag--${toneForGrade(grade)}`,
      className ?? "",
    ]
      .filter(Boolean)
      .join(" ")}
  >
    {grade}
  </span>
);
