import React, { useEffect, useState } from "react";

export type AvatarSize = "sm" | "md" | "lg";

export interface AvatarProps {
  src?: string | null;
  name: string;
  size?: AvatarSize;
  className?: string;
}

/** 圆形头像：缺素材使用中性首字占位，不借用其他角色或声骸图。 */
export const Avatar: React.FC<AvatarProps> = ({
  src,
  name,
  size = "md",
  className,
}) => {
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setFailed(false);
  }, [src]);

  const showImage = Boolean(src) && !failed;
  const initial = name.trim().slice(0, 1) || "—";

  return (
    <span
      className={["avatar", className ?? ""].filter(Boolean).join(" ")}
      data-size={size}
      aria-hidden="true"
    >
      {showImage ? (
        <img
          className="avatar__img"
          src={src ?? undefined}
          alt=""
          loading="lazy"
          onError={() => setFailed(true)}
        />
      ) : (
        initial
      )}
    </span>
  );
};
