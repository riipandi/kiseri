import React from "react";
import timeline from "./generated/timeline.json";
import { color, sans } from "./theme";
import { ramp, useSeconds } from "./time";

export const Title: React.FC<{
  readonly from: number;
  readonly to: number;
  readonly text: string;
  readonly sub: string;
  readonly top?: number;
  readonly size?: number;
  readonly width?: number;
}> = ({ from, to, text, sub, top = 370, size = 84, width = 660 }) => {
  const t = useSeconds();
  if (t < from || t > to + 0.4) return null;
  const leave = ramp(t, to, 0.4);
  const word = (i: number) => {
    const k = ramp(t, from + i * 0.07, 0.6) * (1 - leave);
    return {
      display: "inline-block",
      opacity: k,
      filter: k < 0.995 ? `blur(${(1 - k) * 14}px)` : undefined,
      translate: `0 ${(1 - ramp(t, from + i * 0.07, 0.7)) * 22}px`,
    };
  };
  const words = text.split(" ");
  return (
    <div style={{ position: "absolute", left: 110, top, width, fontFamily: sans, color: color.paper }}>
      <div style={{ fontSize: size, lineHeight: 1.04, fontWeight: 650, letterSpacing: "-0.025em" }}>
        {words.map((w, i) => (
          <React.Fragment key={i}>
            <span style={word(i)}>{w}</span>{" "}
          </React.Fragment>
        ))}
      </div>
      <div
        style={{
          ...word(words.length + 1),
          display: "block",
          marginTop: 20,
          fontSize: 36,
          lineHeight: 1.3,
          color: "#c4cfdd",
        }}
      >
        {sub}
      </div>
    </div>
  );
};

export const Captions: React.FC = () => {
  const t = useSeconds();
  const caption = timeline.captions.find((c, i) => {
    const next = timeline.captions[i + 1]?.start ?? Infinity;
    return t >= c.start && t < Math.min(next, c.end + 0.6);
  });
  return (
    <>
      <div
        style={{
          position: "absolute",
          left: 0,
          right: 0,
          bottom: 0,
          height: 210,
          background: "linear-gradient(transparent, rgba(6,9,12,0.85))",
        }}
      />
      {caption ? (
        <div
          style={{
            position: "absolute",
            left: 0,
            right: 0,
            bottom: 62,
            textAlign: "center",
            fontFamily: sans,
            fontWeight: 500,
            fontSize: 42,
            color: color.paper,
          }}
        >
          {caption.text}
        </div>
      ) : null}
    </>
  );
};
