import React from "react";
import { place } from "./Panel";
import { color, mono, sans } from "./theme";
import { type Pose, ramp } from "./time";

const branches = [
  { name: "From", leaf: "wizard as w" },
  { name: "Join", leaf: "house as h" },
  { name: "Selection", leaf: "2 columns" },
  { name: "Where", leaf: "h.name =" },
  { name: "OrderBy", leaf: "first_name" },
];
const width = 960;
const height = 560;
const column = (i: number) => 96 + i * 192;
const rootAt = { x: width / 2, y: 60 };
const valueY = 480;

/** Where the bound value sits, relative to the tree's center. */
export const valueSpot = { x: column(3) - width / 2, y: valueY - height / 2 };

/** The query as a tree. `grown` is how many branches exist, and `lit` the glow of each branch. */
export const Tree: React.FC<{
  readonly at: Pose;
  readonly t: number;
  readonly rootFrom: number;
  readonly branchFrom: (i: number) => number;
  readonly lit: (i: number) => number;
  readonly valueShown: number;
}> = ({ at, t, rootFrom, branchFrom, lit, valueShown }) => {
  if (at.opacity <= 0.001) return null;
  const pill = (x: number, y: number, k: number, glow: number): React.CSSProperties => ({
    position: "absolute",
    left: x,
    top: y,
    transform: `translate(-50%, -50%) scale(${0.6 + 0.4 * k})`,
    opacity: k,
    padding: "10px 20px",
    borderRadius: 40,
    whiteSpace: "nowrap",
    background: "#15202a",
    border: `3px solid ${color.teal400}`,
    boxShadow: `0 0 ${12 + 34 * glow}px rgba(45,212,191,${0.15 + 0.65 * glow})`,
    color: color.paper,
    fontFamily: sans,
    fontWeight: 600,
    fontSize: 29,
  });
  const line = (key: string, x1: number, y1: number, x2: number, y2: number, k: number, glow: number) => (
    <line
      key={key}
      x1={x1}
      y1={y1}
      x2={x1 + (x2 - x1) * k}
      y2={y1 + (y2 - y1) * k}
      stroke={color.teal400}
      strokeOpacity={k * (0.45 + 0.55 * glow)}
      strokeWidth={4 + 3 * glow}
      strokeLinecap="round"
    />
  );
  return (
    <div style={{ ...place(at), width, height }}>
      <svg width={width} height={height} style={{ position: "absolute", overflow: "visible" }}>
        {branches.map((b, i) => {
          const k = ramp(t, branchFrom(i), 0.6);
          return (
            <React.Fragment key={b.name}>
              {line("a", rootAt.x, rootAt.y, column(i), 220, k, lit(i))}
              {line("b", column(i), 220, column(i), 350, ramp(t, branchFrom(i) + 0.2, 0.5), lit(i))}
            </React.Fragment>
          );
        })}
        {line("v", column(3), 350, column(3), valueY, valueShown, lit(3))}
      </svg>
      <div style={pill(rootAt.x, rootAt.y, ramp(t, rootFrom), 0.5)}>SelectQuery</div>
      {branches.map((b, i) => (
        <React.Fragment key={b.name}>
          <div style={pill(column(i), 220, ramp(t, branchFrom(i) + 0.15), lit(i))}>{b.name}</div>
          <div
            style={{
              ...pill(column(i), 350, ramp(t, branchFrom(i) + 0.35), 0),
              border: "2px solid #46566a",
              boxShadow: "none",
              fontFamily: mono,
              fontWeight: 500,
              fontSize: 23,
              padding: "9px 12px",
            }}
          >
            {b.leaf}
          </div>
        </React.Fragment>
      ))}
    </div>
  );
};
