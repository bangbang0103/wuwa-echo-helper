import React, { useEffect, useState } from "react";

export interface PortraitProps {
  src?: string | null;
  name: string;
  className?: string;
}

/** 立绘容器：素材降对比度，数据层与素材分离。 */
export const Portrait: React.FC<PortraitProps> = ({ src, name, className }) => {
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    setFailed(false);
  }, [src]);

  const showImage = Boolean(src) && !failed;

  return (
    <div className={["portrait", className ?? ""].filter(Boolean).join(" ")}>
      {showImage ? (
        <img
          className="portrait__img"
          src={src ?? undefined}
          alt={`${name} 立绘`}
          onError={() => setFailed(true)}
        />
      ) : (
        <div className="portrait__fallback">
          <span className="portrait__fallback-mark" aria-hidden="true">
            {name.trim().slice(0, 1) || "—"}
          </span>
          <span>无立绘素材</span>
        </div>
      )}
      <span className="portrait__scrim" aria-hidden="true" />
    </div>
  );
};
