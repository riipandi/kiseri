import React from "react";
import type { Pose } from "./time";
import { color, sans } from "./theme";

export const place = (p: Pose): React.CSSProperties => ({
  position: "absolute",
  left: "50%",
  top: "50%",
  opacity: p.opacity,
  transform: `translate3d(${p.x}px, ${p.y}px, ${p.z}px) rotateX(${p.rx}deg) rotateY(${p.ry}deg) scale(${p.scale}) translate(-50%, -50%)`,
  transformOrigin: "0 0",
});

/** A floating window. `glow` lights its edge while the narration talks about it. */
export const Panel: React.FC<{
  readonly at: Pose;
  readonly width: number;
  readonly height: number;
  readonly title: string;
  readonly glow?: number;
  readonly glowColor?: string;
  readonly children: React.ReactNode;
}> = ({ at, width, height, title, glow = 0, glowColor = "45,212,191", children }) => {
  if (at.opacity <= 0.001) return null;
  // The slab under the face shifts with the turn, which reads as thickness.
  const edge = Math.max(-14, Math.min(14, -at.ry * 1.1));
  return (
    <div style={{ ...place(at), width, height }}>
      <div
        style={{ position: "absolute", inset: 0, borderRadius: 20, background: "#26303d", translate: `${edge}px 6px` }}
      />
      <div
        style={{
          position: "absolute",
          inset: 0,
          borderRadius: 20,
          overflow: "hidden",
          background: "#111820",
          border: `2px solid rgba(${glowColor},${0.2 + 0.7 * glow})`,
          boxShadow: `0 40px 90px rgba(0,0,0,0.5), 0 0 ${20 + 60 * glow}px rgba(${glowColor},${0.05 + 0.34 * glow})`,
        }}
      >
        <div
          style={{
            height: 54,
            display: "flex",
            alignItems: "center",
            gap: 11,
            padding: "0 24px",
            background: "#1a232e",
            color: color.muted,
            fontFamily: sans,
            fontWeight: 500,
            fontSize: 24,
          }}
        >
          {[0, 1, 2].map((i) => (
            <div key={i} style={{ width: 13, height: 13, borderRadius: 7, background: "#435063" }} />
          ))}
          <div style={{ marginLeft: 12 }}>{title}</div>
        </div>
        <div style={{ position: "absolute", inset: "54px 0 0", padding: "26px 36px", overflow: "hidden" }}>
          {children}
        </div>
      </div>
    </div>
  );
};

/** Swaps panel content: the old leaves with a short blur while the new arrives. */
export const Swap: React.FC<{ readonly amount: number; readonly children: React.ReactNode }> = ({
  amount,
  children,
}) =>
  amount <= 0.001 ? null : (
    <div
      style={{
        position: "absolute",
        inset: 0,
        padding: "inherit",
        opacity: amount,
        filter: amount < 0.999 ? `blur(${(1 - amount) * 10}px)` : undefined,
      }}
    >
      {children}
    </div>
  );
