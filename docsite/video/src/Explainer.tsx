import React from "react";
import { Audio } from "@remotion/media";
import { AbsoluteFill, Img, staticFile } from "remotion";
import cli from "./generated/cli.json";
import samples from "./generated/samples.json";
import { breakClauses, Code } from "./Code";
import { Panel, place, Swap } from "./Panel";
import { Captions, Title } from "./Text";
import { color, mono, sans } from "./theme";
import { at, during, type Move, pose, ramp, sceneEnd, sceneStart, useSeconds } from "./time";
import { Tree, valueSpot } from "./Tree";

const { snippets, sql } = samples;

/** The one window that lives through the film: glued string, query, transaction, structs. */
const mainMoves: Move[] = [
  [0, { x: 330, y: 60, scale: 1.7, ry: -22, rx: 6, opacity: 0 }],
  [0.05, { opacity: 1 }, 0.8],
  [2.2, { x: 360, y: -40, scale: 1, ry: -11, rx: 3 }, 3],
  [at("strings", 2), { scale: 1.08, ry: -6 }, 2],
  [at("orm", -0.5), { x: -1700, ry: 30, opacity: 0 }, 1.3],
  [sceneStart("intro") + 1, { x: 1700, ry: -30 }, 0.5],
  [sceneStart("how") - 0.9, { x: 380, y: -30, scale: 1, ry: -10, rx: 3, opacity: 1 }, 1.4],
  [at("tree", -0.5), { x: -440, y: 90, scale: 0.86, ry: 9 }, 1.4],
  [at("walk", -0.6), { x: -1750, ry: 28 }, 1.3],
  [at("compile", -0.6), { x: -440, y: 60, scale: 0.88, ry: 8 }, 1.4],
  [at("nine", 0.2), { x: 330, y: -230, scale: 0.72, ry: 0, rx: 4 }, 1.5],
  [sceneStart("run") - 0.2, { x: 335, y: -40, scale: 0.97, ry: -8, rx: 2 }, 1.4],
  [at("commit", -0.4), { scale: 1, ry: -5 }, 1.6],
  [at("decode", -0.3), { scale: 0.97, ry: -9 }, 1.4],
  [sceneEnd("run") - 0.5, { x: 1900, ry: -30 }, 1.2],
];

const sqlMoves: Move[] = [
  [0, { x: 1800, y: 60, scale: 0.98, ry: -26, rx: 2 }],
  [at("walk", -0.5), { x: 460, ry: -8 }, 1.4],
  [at("value"), { scale: 1.01, ry: -4 }, 1.8],
  [at("compile", -0.4), { scale: 0.94, ry: -8, y: 60 }, 1.4],
  [at("spellings", -0.4), { x: 1800, ry: -30 }, 1.2],
];

const treeMoves: Move[] = [
  [0, { x: 450, y: 60, scale: 0.98, ry: -7 }],
  [at("walk", -0.6), { x: -492, ry: 7, scale: 0.87 }, 1.4],
  [at("compile", -0.6), { opacity: 0, z: -500 }, 1],
];

const Backdrop: React.FC<{ t: number }> = ({ t }) => {
  const drift = (speed: number, phase: number) => Math.sin(t * speed + phase);
  const glow = (x: number, y: number, r: number, tint: string) =>
    `radial-gradient(circle ${r}px at ${x}px ${y}px, ${tint}, transparent)`;
  return (
    <AbsoluteFill
      style={{
        backgroundColor: color.ink,
        backgroundImage: [
          glow(1500 + 180 * drift(0.09, 0), 250 + 120 * drift(0.12, 1), 1000, "rgba(20,184,166,0.26)"),
          glow(250 + 160 * drift(0.08, 2), 950 + 90 * drift(0.11, 3), 850, "rgba(15,118,110,0.30)"),
          glow(950 + 260 * drift(0.06, 4), 1200, 700, "rgba(255,216,77,0.05)"),
        ].join(","),
      }}
    >
      {/* Grain hides the bands that 8-bit video draws in a dark gradient. */}
      <Img src={staticFile("grain.png")} style={{ position: "absolute", width: 1920, height: 1080, opacity: 0.05 }} />
    </AbsoluteFill>
  );
};

const Strip: React.FC<{ tint: string; amount: number; children: React.ReactNode; bottom?: number }> = ({
  tint,
  amount,
  children,
  bottom = 26,
}) => (
  <div
    style={{
      position: "absolute",
      left: 30,
      right: 30,
      bottom,
      padding: "14px 22px",
      borderRadius: 12,
      background: "#0b1117",
      borderLeft: `5px solid ${tint}`,
      color: tint,
      fontFamily: mono,
      fontWeight: 500,
      fontSize: 25,
      lineHeight: 1.45,
      opacity: amount,
      translate: `0 ${(1 - amount) * 24}px`,
    }}
  >
    {children}
  </div>
);

const MainWindow: React.FC<{ t: number }> = ({ t }) => {
  const queryIn = sceneStart("how") - 0.5;
  const driverIn = sceneStart("run") - 0.1;
  const transactionIn = at("transaction", -0.5);
  const decodeIn = at("decode", -0.3);
  const big = ramp(t, driverIn, 1) * 1;
  const width = 970 + 140 * big;
  const height = 490 + 140 * big;

  const branchLine = [0, 1, 2, 3, 4].map((i) => at("tree", 0.2 + i * 0.62)).filter((s) => t >= s).length;
  const treeFocus = during(t, at("tree", 0.2), at("walk", -0.6));
  const compileFocus = during(t, at("compile", 1.8), at("keep", -0.6));

  const step = (from: number, to: number) => t >= from && t < to;
  const lines = step(transactionIn, at("transaction", 2.2))
    ? [1, 2, 3, 4]
    : step(transactionIn, at("transaction", 3.5))
      ? [5]
      : step(transactionIn, at("commit"))
        ? [6, 7, 8]
        : step(transactionIn, at("rollback"))
          ? [9]
          : [6, 7, 8];
  const glued = samples.gluedError.replace(/^database error: /, "");
  const rolledBack = samples.rollbackError.replace(/^database error: /, "");
  const errorAt = at("strings", 3.3);

  return (
    <Panel
      at={pose(t, mainMoves)}
      width={width}
      height={height}
      title={t < 20 ? "shop.rs" : t < transactionIn ? "query.rs" : t < decodeIn ? "adopt.rs" : "wizard.rs"}
      glow={Math.max(
        during(t, errorAt, at("orm")),
        treeFocus * 0.4,
        compileFocus,
        during(t, at("commit"), at("rollback", 1)),
        during(t, at("rollback", 1.1), decodeIn),
      )}
      glowColor={
        during(t, errorAt, at("orm")) > 0 || during(t, at("rollback", 1.1), decodeIn) > 0 ? "255,143,143" : undefined
      }
    >
      <Swap amount={t < 20 ? 1 : 0}>
        <Code source={snippets.concat} language="rust" size={32} shown={(t - 0.8) * 27} cursor={t < 6.5} />
        <Strip tint={color.error} amount={ramp(t, errorAt)}>
          select * from shop where name = 'Zonko
          <span style={{ background: color.sun, color: color.ink, borderRadius: 4, padding: "0 4px" }}>'</span>s'
          <br />
          {glued}
        </Strip>
      </Swap>
      <Swap amount={ramp(t, queryIn, 0.4) * (1 - ramp(t, driverIn, 0.5))}>
        <Code
          source={snippets.query}
          language="rust"
          size={28}
          shown={(t - at("chain")) * 62}
          cursor={t < at("chain", 5)}
          lines={compileFocus > 0 ? [6] : branchLine ? [branchLine] : []}
          focus={Math.max(treeFocus * (branchLine ? 1 : 0), compileFocus)}
        />
      </Swap>
      <Swap amount={ramp(t, driverIn + 0.2, 0.5) * (1 - ramp(t, transactionIn, 0.5))}>
        <Code
          source={`${snippets.driver}\n\n${snippets.decode}`}
          language="rust"
          size={29}
          lines={t < at("driver", 1.3) ? [0, 1] : [3, 4, 5, 6, 7]}
          focus={during(t, at("driver"), transactionIn)}
        />
      </Swap>
      <Swap amount={ramp(t, transactionIn + 0.1, 0.5) * (1 - ramp(t, decodeIn, 0.5))}>
        <Code
          source={snippets.transaction}
          language="rust"
          size={24.5}
          lines={lines}
          focus={during(t, at("transaction", 0.2), decodeIn)}
        />
        <Strip tint={color.error} amount={ramp(t, at("rollback", 1.1)) * (1 - ramp(t, decodeIn, 0.4))} bottom={16}>
          {rolledBack}
        </Strip>
      </Swap>
      <Swap amount={ramp(t, decodeIn + 0.1, 0.5)}>
        <Code
          source={`${snippets.struct}\n\n${snippets.decode}`}
          language="rust"
          size={25}
          lines={t > at("decode", 3.7) ? [0] : [9]}
          focus={during(t, at("decode", 1.6), sceneEnd("run"))}
        />
        <Strip tint={color.teal400} amount={ramp(t, at("decode", 2.2))} bottom={16}>
          {samples.decoded}
        </Strip>
      </Swap>
    </Panel>
  );
};

type Dialect = keyof typeof sql;
const tour: { dialect: Dialect; name: string; from: number; mark: RegExp }[] = [
  { dialect: "postgres", name: "Postgres", from: 0, mark: /^\$1$/ },
  { dialect: "sqlite", name: "SQLite", from: at("sqlite", -0.25), mark: /^\?$/ },
  { dialect: "mysql", name: "MySQL", from: at("mysql", -0.25), mark: /^`/ },
  { dialect: "mssql", name: "SQL Server", from: at("mssql", -0.25), mark: /^\[/ },
];

const SqlWindow: React.FC<{ t: number }> = ({ t }) => {
  const current = tour.filter((d) => t >= d.from).pop()!;
  const postgres = breakClauses(sql.postgres.sql);
  const shown = (t - at("walk", 0.5)) * (postgres.length / 2.8);
  const valueMark = during(t, at("value", 1.4), at("quoted", -0.3));
  const quotedMark = during(t, at("quoted", 0.5), at("compile", -0.4));
  const tourMark = t >= tour[1].from ? ramp(t, current.from + 0.5, 0.5) : during(t, at("postgres"), 999);
  const landed = ramp(t, at("value", 3.1), 0.4);
  return (
    <Panel
      at={pose(t, sqlMoves)}
      width={890}
      height={560}
      title={`Compiled for ${current.name}`}
      glow={Math.max(
        valueMark,
        quotedMark,
        during(t, at("compile", 3), at("keep")),
        0.7 * during(t, at("postgres"), at("spellings")),
      )}
    >
      {tour.map((d, i) => {
        const next = tour[i + 1]?.from ?? Infinity;
        return (
          <Swap key={d.dialect} amount={(i === 0 ? 1 : ramp(t, d.from, 0.5)) * (1 - ramp(t, next, 0.35))}>
            <Code
              source={breakClauses(sql[d.dialect].sql)}
              language="sql"
              size={28}
              shown={i === 0 ? shown : undefined}
              mark={quotedMark > 0 ? /^"/ : d.mark}
              markAmount={quotedMark > 0 ? quotedMark : valueMark > 0 ? valueMark : tourMark}
            />
          </Swap>
        );
      })}
      <div
        style={{
          position: "absolute",
          left: 0,
          right: 0,
          bottom: 0,
          height: 104,
          background: "#0b1117",
          borderTop: "2px solid #26303d",
          padding: "0 36px",
          display: "flex",
          alignItems: "center",
          gap: 26,
          opacity: ramp(t, at("value", 0.6)),
        }}
      >
        <span style={{ fontFamily: sans, fontSize: 28, color: color.muted }}>Parameters</span>
        <span style={{ fontFamily: mono, fontSize: 28, fontWeight: 500, color: "#f5d98b", opacity: landed }}>
          {sql.postgres.parameters}
        </span>
      </div>
    </Panel>
  );
};

/** The value leaves its place in the tree and lands in the parameter list, never crossing the SQL text. */
const TravelingValue: React.FC<{ t: number }> = ({ t }) => {
  const shown = ramp(t, at("tree", 0.2 + 3 * 0.62 + 0.5)) * (1 - ramp(t, at("value", 3.1), 0.4));
  if (shown <= 0) return null;
  const tree = pose(t, treeMoves);
  const landing = pose(t, sqlMoves);
  const start = { x: tree.x + valueSpot.x * tree.scale, y: tree.y + valueSpot.y * tree.scale };
  const end = { x: landing.x + 60, y: landing.y + 228 * landing.scale };
  const k = pose(t, [
    [0, { x: 0 }],
    [at("value", 1.5), { x: 1 }, 1.7],
  ]).x;
  const glow = during(t, at("value"), at("value", 3.2));
  return (
    <div
      style={{
        ...place({
          x: start.x + (end.x - start.x) * k,
          y: start.y + (end.y - start.y) * k + Math.sin(k * Math.PI) * 60,
          z: 0,
          rx: 0,
          ry: tree.ry * (1 - k),
          scale: 1 + 0.15 * glow,
          opacity: shown,
        }),
        padding: "10px 20px",
        borderRadius: 40,
        background: "#2b2610",
        border: `3px solid ${color.sun}`,
        boxShadow: `0 0 ${14 + 40 * glow}px rgba(255,216,77,${0.25 + 0.5 * glow})`,
        color: color.sun,
        fontFamily: mono,
        fontWeight: 600,
        fontSize: 25,
      }}
    >
      "Gryffindor"
    </div>
  );
};

/** SQL that leaves an ORM where the caller cannot read it. */
const HiddenSql: React.FC<{ t: number }> = ({ t }) => {
  const from = at("orm", -0.3);
  const p = pose(t, [
    [0, { x: 1600, y: -40, ry: -30, rx: 3 }],
    [from, { x: 400, ry: -9 }, 1.3],
    [sceneEnd("problem") - 0.5, { x: 500, z: -700, opacity: 0 }, 1],
  ]);
  const fog = ramp(t, at("orm", 2.2), 1.4);
  if (t < from || t > 22) return null;
  return (
    <Panel at={p} width={940} height={500} title="What the database receives" glow={0.3}>
      {[620, 480, 700, 540, 640, 400].map((w, i) => {
        const k = ramp(t, from + 0.8 + i * 0.16, 0.5);
        return (
          <div
            key={i}
            style={{
              display: "flex",
              gap: 16,
              marginTop: 24,
              opacity: k * (1 - 0.55 * fog),
              filter: `blur(${3 + 9 * fog}px)`,
            }}
          >
            <div style={{ width: 110, height: 28, borderRadius: 8, background: "#8fb8ff" }} />
            <div style={{ width: w * k, height: 28, borderRadius: 8, background: "#7d8ca0" }} />
          </div>
        );
      })}
      <div
        style={{
          position: "absolute",
          inset: 0,
          display: "grid",
          placeItems: "center",
          fontFamily: sans,
          fontWeight: 650,
          fontSize: 190,
          color: color.sun,
          opacity: fog,
        }}
      >
        ?
      </div>
    </Panel>
  );
};

const Logo: React.FC<{ t: number; from: number; to: number; y: number; width: number }> = ({
  t,
  from,
  to,
  y,
  width,
}) => {
  const k = ramp(t, from, 1) * (1 - ramp(t, to, 0.6));
  return k <= 0 ? null : (
    <Img
      src={staticFile("logo-wordmark-dark.svg")}
      style={{
        position: "absolute",
        left: 960 - (width * (0.92 + 0.08 * k)) / 2,
        top: y,
        width: width * (0.92 + 0.08 * k),
        opacity: k,
      }}
    />
  );
};

const Centered: React.FC<{
  t: number;
  from: number;
  to: number;
  y: number;
  size: number;
  tint?: string;
  weight?: number;
  children: React.ReactNode;
}> = ({ t, from, to, y, size, tint = color.paper, weight = 600, children }) => {
  const k = ramp(t, from, 0.8) * (1 - ramp(t, to, 0.5));
  return k <= 0 ? null : (
    <div
      style={{
        position: "absolute",
        left: 0,
        right: 0,
        top: y,
        textAlign: "center",
        fontFamily: sans,
        fontWeight: weight,
        fontSize: size,
        letterSpacing: "-0.02em",
        color: tint,
        opacity: k,
        filter: k < 0.995 ? `blur(${(1 - k) * 12}px)` : undefined,
        translate: `0 ${(1 - ramp(t, from, 0.8)) * 20}px`,
      }}
    >
      {children}
    </div>
  );
};

/** The same `where` clause, as each dialect wrote it. */
const Spellings: React.FC<{ t: number }> = ({ t }) => {
  const from = at("spellings", -0.2);
  const to = at("nine", 0.1);
  if (t < from || t > to + 1) return null;
  return (
    <>
      {tour.map((d, i) => {
        const p = pose(t, [
          [0, { x: 1300, y: -165 + i * 150, ry: -24, opacity: 0 }],
          [from + i * 0.14, { x: 450, ry: -8, opacity: 1 }, 0.9],
          [to + i * 0.05, { x: 1300, ry: -28, opacity: 0 }, 0.8],
        ]);
        const where = breakClauses(sql[d.dialect].sql)
          .split("\n")
          .find((l) => l.startsWith("where"))!;
        return (
          <div
            key={d.dialect}
            style={{
              ...place(p),
              width: 800,
              height: 124,
              borderRadius: 18,
              background: "#111820",
              border: "2px solid rgba(45,212,191,0.45)",
              boxShadow: "0 24px 50px rgba(0,0,0,0.4)",
              display: "flex",
              alignItems: "center",
              padding: "0 32px",
              gap: 28,
            }}
          >
            <div style={{ width: 180, fontFamily: sans, fontWeight: 600, fontSize: 32, color: color.teal400 }}>
              {d.name}
            </div>
            <Code source={where} language="sql" size={30} mark={d.mark} markAmount={ramp(t, from + 0.8 + i * 0.14)} />
          </div>
        );
      })}
    </>
  );
};

const databases = ["SQLite", "Postgres", "MySQL", "MariaDB", "Turso", "libSQL", "DuckDB", "SQL Server", "ClickHouse"];

const Databases: React.FC<{ t: number }> = ({ t }) => {
  const from = at("nine", 1.7);
  const leave = ramp(t, sceneEnd("dialects") - 0.5, 0.7);
  if (t < from || leave === 1) return null;
  // Five in the first row and four in the second, both centered.
  const spots = databases.map((_, i) =>
    i < 5 ? { x: 960 + (i - 2) * 340, y: 700 } : { x: 960 + (i - 6.5) * 340, y: 835 },
  );
  const source = { x: 1290, y: 500 };
  return (
    <AbsoluteFill style={{ opacity: 1 - leave }}>
      <svg width={1920} height={1080} style={{ position: "absolute" }}>
        {spots.map((s, i) => {
          const start = from + i * 0.2;
          const k = ramp(t, start, 0.8);
          const pulse = ((t - start) * 0.7) % 1;
          const path = `M${source.x} ${source.y} C${source.x} ${source.y + 100}, ${s.x} 560, ${s.x} 655 L${s.x} ${s.y - 38}`;
          return (
            <React.Fragment key={i}>
              <path
                d={path}
                pathLength={1}
                fill="none"
                stroke={color.teal400}
                strokeWidth={3}
                strokeOpacity={0.5}
                strokeDasharray="1 1"
                strokeDashoffset={1 - k}
              />
              {k > 0.95 ? (
                <path
                  d={path}
                  pathLength={1}
                  fill="none"
                  stroke="#b9fff4"
                  strokeWidth={5}
                  strokeLinecap="round"
                  strokeDasharray="0.05 1.2"
                  strokeDashoffset={-pulse}
                  strokeOpacity={Math.sin(pulse * Math.PI)}
                />
              ) : null}
            </React.Fragment>
          );
        })}
      </svg>
      {spots.map((s, i) => {
        const k = ramp(t, from + 0.35 + i * 0.2, 0.6);
        return (
          <div
            key={i}
            style={{
              position: "absolute",
              left: s.x,
              top: s.y,
              transform: `translate(-50%, -50%) scale(${0.7 + 0.3 * k})`,
              opacity: k,
              width: 270,
              textAlign: "center",
              padding: "17px 0",
              borderRadius: 18,
              background: "#14202a",
              border: `3px solid ${color.teal400}`,
              boxShadow: "0 0 30px rgba(45,212,191,0.28)",
              fontFamily: sans,
              fontWeight: 600,
              fontSize: 36,
              color: color.paper,
            }}
          >
            {databases[i]}
          </div>
        );
      })}
    </AbsoluteFill>
  );
};

const Table: React.FC<{
  t: number;
  name: string;
  header: string[];
  first: string[];
  second: string[];
  firstAt: number;
  secondAt: number;
  y: number;
}> = ({ t, name, header, first, second, firstAt, secondAt, y }) => {
  const p = pose(t, [
    [0, { x: -1400, y, ry: 20 }],
    [at("transaction", 0.1), { x: -585, ry: 7 }, 1.2],
    [at("decode", -0.4), { x: -1400, ry: 24 }, 1.1],
  ]);
  const saved = during(t, at("commit", 0.7), at("rollback"));
  const gone = ramp(t, at("rollback", 1.5), 0.5);
  const row = (cells: string[], style: React.CSSProperties) => (
    <div style={{ display: "flex", height: 48, alignItems: "center", ...style }}>
      {cells.map((c, i) => (
        <div key={i} style={{ width: i === 0 ? "46%" : "54%" }}>
          {c}
        </div>
      ))}
    </div>
  );
  return t < at("transaction") || t > sceneEnd("run") ? null : (
    <div
      style={{
        ...place(p),
        width: 520,
        height: 208,
        borderRadius: 18,
        background: "#111820",
        padding: "14px 28px",
        border: `2px solid rgba(45,212,191,${0.25 + 0.75 * saved})`,
        boxShadow: `0 24px 50px rgba(0,0,0,0.4), 0 0 ${60 * saved}px rgba(45,212,191,${0.4 * saved})`,
        fontFamily: mono,
        fontWeight: 500,
        fontSize: 25,
        color: color.paper,
      }}
    >
      <div
        style={{
          display: "flex",
          justifyContent: "space-between",
          fontFamily: sans,
          fontWeight: 600,
          fontSize: 28,
          color: color.teal400,
          height: 38,
        }}
      >
        {name}
        <span style={{ opacity: saved, fontSize: 25 }}>committed</span>
      </div>
      {row(header, { color: color.muted, height: 40, borderBottom: "2px solid #2b3745" })}
      {row(first, { opacity: ramp(t, firstAt) })}
      {row(second, { opacity: ramp(t, secondAt, 0.4) * (1 - gone), color: color.error, translate: `${gone * 60}px 0` })}
    </div>
  );
};

/** Replays the recorded session: typing is animated, the output is the recording. */
const typeSpeed = 34;
const cues = [
  at("create"),
  at("create", 2.1),
  at("migrate"),
  at("migrate", 1.7),
  at("checksum", 0.6),
  at("checksum", 3.1),
  at("ask", 0.3),
];

const Terminal: React.FC<{ t: number }> = ({ t }) => {
  const size = 25;
  const lineHeight = size * 1.5;
  const columns = 78;
  const p = pose(t, [
    [0, { x: 1900, y: -40, ry: -30, rx: 3 }],
    [sceneStart("cli") - 0.6, { x: 250, ry: -8 }, 1.5],
    [at("create", 1.8), { ry: -4, scale: 1.02 }, 3],
    [at("checksum", 3), { ry: -7, scale: 1 }, 2],
    [sceneEnd("cli") - 0.5, { x: 1900, ry: -30 }, 1.2],
  ]);
  if (t < sceneStart("cli") - 0.6 || t > sceneEnd("cli") + 1) return null;
  const rows: { text: string; prompt: boolean; from: number }[] = [];
  let scroll = 0;
  let filled = 0;
  cli.session.forEach(({ command, events }, i) => {
    const typedAt = cues[i];
    const doneAt = typedAt + command.length / typeSpeed + 0.12;
    rows.push({ text: command, prompt: true, from: typedAt });
    filled += Math.ceil((command.length + 2) / columns);
    const step = (needed: number, time: number) => {
      const overflow = Math.max(0, needed - 15) * lineHeight;
      scroll += (overflow - scroll) * ramp(t, time, 0.45);
    };
    step(filled, typedAt - 0.1);
    for (const [delay, chunk] of events as [number, string][]) {
      for (const text of chunk.trimEnd().split("\n")) {
        rows.push({ text, prompt: false, from: doneAt + delay });
        filled += 1;
      }
    }
    step(filled, doneAt);
  });
  return (
    <Panel at={p} width={1250} height={680} title={`~/hogwarts  (${cli.version})`} glow={0.35}>
      <div style={{ height: 15 * lineHeight, overflow: "hidden" }}>
        <div
          style={{
            fontFamily: mono,
            fontSize: size,
            lineHeight: `${lineHeight}px`,
            fontWeight: 500,
            whiteSpace: "pre-wrap",
            wordBreak: "break-all",
            fontVariantLigatures: "none",
            width: `${columns}ch`,
            color: "#c6d1de",
            translate: `0 ${-scroll}px`,
          }}
        >
          {t < cues[0] ? (
            <span style={{ color: color.teal400 }}>
              $ <span style={{ background: color.teal400 }}> </span>
            </span>
          ) : null}
          {rows.map((r, i) => {
            if (t < r.from) return null;
            if (r.prompt) {
              const typed = Math.floor((t - r.from) * typeSpeed);
              return (
                <div key={i} style={{ color: color.paper }}>
                  <span style={{ color: color.teal400 }}>$ </span>
                  {r.text.slice(0, typed)}
                  {typed < r.text.length ? <span style={{ background: color.teal400 }}> </span> : null}
                </div>
              );
            }
            const parts = r.text.split(/(\b(?:applied(?= {2})|changed|migrated|created)\b|-- \+kiseri-\w+)/);
            return (
              <div
                key={i}
                style={{
                  minHeight: lineHeight,
                  background: r.text.includes("  changed  ") ? "rgba(255,216,77,0.14)" : undefined,
                }}
              >
                {parts.map((part, j) => (
                  <span
                    key={j}
                    style={
                      j % 2 ? { color: part === "changed" ? color.sun : color.teal400, fontWeight: 700 } : undefined
                    }
                  >
                    {part}
                  </span>
                ))}
              </div>
            );
          })}
        </div>
      </div>
    </Panel>
  );
};

const limits = [
  { from: at("notorm", 1.4), text: "Not an ORM", sub: "No relations, no change tracking" },
  { from: at("early"), text: "Below 1.0", sub: "The API can still change" },
  { from: at("production"), text: "Not proven in production", sub: "Tested against real databases" },
  { from: at("honest"), text: "Limitations, in the open", sub: "riipandi.github.io/kiseri" },
];

/** The query tree's trunk and nodes again, now holding the limits. */
const Limits: React.FC<{ t: number }> = ({ t }) => {
  const from = sceneStart("limits") + 0.2;
  const leave = ramp(t, sceneEnd("limits") - 0.4, 0.6);
  if (t < from || leave === 1) return null;
  const y = (i: number) => 175 + i * 180;
  const reach = limits.reduce((sum, l, i) => sum + (i === 0 ? 0 : 180 * ramp(t, l.from - 0.4, 0.7)), 0);
  return (
    <div style={{ position: "absolute", inset: 0, opacity: 1 - leave, perspective: 2200 }}>
      <div
        style={{
          position: "absolute",
          inset: 0,
          transform: `rotateY(${-6 + 3 * ramp(t, from, 14)}deg)`,
          transformOrigin: "70% 50%",
        }}
      >
        <div
          style={{
            position: "absolute",
            left: 877,
            top: y(0),
            width: 6,
            height: reach,
            background: color.teal500,
            borderRadius: 3,
            opacity: ramp(t, limits[0].from),
          }}
        />
        {limits.map((l, i) => {
          const k = ramp(t, l.from, 0.7);
          const next = limits[i + 1]?.from ?? Infinity;
          const now = during(t, l.from, next);
          return (
            <div key={i} style={{ position: "absolute", left: 860, top: y(i), opacity: k * (0.62 + 0.38 * now) }}>
              <div
                style={{
                  position: "absolute",
                  left: 0,
                  top: -20,
                  width: 40,
                  height: 40,
                  borderRadius: 20,
                  background: color.teal400,
                  scale: String(k),
                  boxShadow: `0 0 ${50 * now}px rgba(45,212,191,0.9)`,
                }}
              />
              <div
                style={{
                  position: "absolute",
                  left: 84 + (1 - k) * 40,
                  top: -42,
                  width: 860,
                  fontFamily: sans,
                  fontWeight: 650,
                  fontSize: 58,
                  letterSpacing: "-0.02em",
                  color: color.paper,
                }}
              >
                {l.text}
              </div>
              <div
                style={{
                  position: "absolute",
                  left: 84 + (1 - k) * 40,
                  top: 34,
                  width: 860,
                  fontFamily: sans,
                  fontSize: 34,
                  color: "#c4cfdd",
                }}
              >
                {l.sub}
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
};

export const Explainer: React.FC = () => {
  const t = useSeconds();
  // SQL clause order, as branch indexes: select, from, inner join, where, order by.
  const walkOrder = [2, 0, 1, 3, 4];
  const lit = (i: number) =>
    Math.max(
      during(t, at("tree", 0.2 + i * 0.62), at("tree", 0.9 + i * 0.62)),
      during(t, at("walk", 0.5 + walkOrder.indexOf(i) * 0.56), at("walk", 1.1 + walkOrder.indexOf(i) * 0.56)),
      i === 3 ? during(t, at("value"), at("value", 1.6)) : 0,
    );
  return (
    <AbsoluteFill style={{ backgroundColor: color.ink }}>
      <Backdrop t={t} />
      <Databases t={t} />
      <AbsoluteFill style={{ perspective: 2200 }}>
        <HiddenSql t={t} />
        <MainWindow t={t} />
        {t > at("tree", -0.4) && t < at("compile", 1) ? (
          <Tree
            at={pose(t, treeMoves)}
            t={t}
            rootFrom={at("tree", -0.2)}
            branchFrom={(i) => at("tree", 0.2 + i * 0.62)}
            lit={lit}
            valueShown={ramp(t, at("tree", 2.4)) * (1 - ramp(t, at("value", 1.5), 0.6))}
          />
        ) : null}
        {t > at("walk", -0.6) && t < at("nine") ? <SqlWindow t={t} /> : null}
        <TravelingValue t={t} />
        <Spellings t={t} />
        <Table
          t={t}
          name="wizard"
          header={["id", "name"]}
          first={["1", "Harry Potter"]}
          second={["2", "Harry Potter"]}
          firstAt={at("transaction", 1.5)}
          secondAt={at("rollback", 0.3)}
          y={20}
        />
        <Table
          t={t}
          name="owl"
          header={["name", "wizard_id"]}
          first={["Hedwig", "1"]}
          second={[]}
          firstAt={at("transaction", 4.2)}
          secondAt={at("rollback", 0.7)}
          y={250}
        />
        <Terminal t={t} />
      </AbsoluteFill>
      <Limits t={t} />

      <Title
        from={at("strings", -0.2)}
        to={at("orm", -0.6)}
        text="Strings break"
        sub="One stray quote is enough."
        width={520}
      />
      <Title
        from={at("orm")}
        to={sceneEnd("problem") - 0.5}
        text="ORMs hide"
        sub="You can lose sight of the SQL."
        width={520}
      />
      <Logo t={t} from={at("meet", -0.6)} to={sceneEnd("intro") - 0.6} y={270} width={720} />
      <Centered t={t} from={at("promise", 1.9)} to={sceneEnd("intro") - 0.6} y={575} size={76}>
        Build SQL in Rust.
      </Centered>
      <Centered t={t} from={at("promise", 3.3)} to={sceneEnd("intro") - 0.6} y={675} size={76} tint={color.teal400}>
        Run exactly what you built.
      </Centered>

      <Title
        from={at("chain", -0.2)}
        to={at("tree", -0.6)}
        text="Write a chain"
        sub="It reads like the SQL you know."
        width={560}
      />
      <Title
        from={at("tree")}
        to={at("walk", -0.6)}
        text="It becomes a tree"
        sub="Each call adds a node."
        top={80}
        size={76}
        width={1400}
      />
      <Title
        from={at("walk")}
        to={at("value", -0.5)}
        text="A dialect writes the SQL"
        sub="It walks the tree, node by node."
        top={80}
        size={76}
        width={1400}
      />
      <Title
        from={at("value")}
        to={at("quoted", -0.5)}
        text="Values stay out of the text"
        sub="They travel as bound parameters."
        top={80}
        size={76}
        width={1400}
      />
      <Title
        from={at("quoted")}
        to={at("compile", -0.5)}
        text="Names are quoted"
        sub="Every table, every column."
        top={80}
        size={76}
        width={1400}
      />
      <Title
        from={at("compile")}
        to={at("keep", -0.5)}
        text="Read it before it runs"
        sub="compile() needs no database."
        top={80}
        size={76}
        width={1400}
      />

      <Title
        from={at("keep")}
        to={at("postgres", -0.4)}
        text="Same chain, new dialect"
        sub="The Rust on the left does not change."
        top={80}
        size={76}
        width={1400}
      />
      <Title
        from={at("postgres")}
        to={at("sqlite", -0.4)}
        text="Postgres"
        sub="$1, a numbered placeholder"
        top={80}
        size={76}
        width={1400}
      />
      <Title
        from={at("sqlite")}
        to={at("mysql", -0.4)}
        text="SQLite"
        sub="?, a question mark"
        top={80}
        size={76}
        width={1400}
      />
      <Title
        from={at("mysql")}
        to={at("mssql", -0.4)}
        text="MySQL"
        sub="Names in backticks"
        top={80}
        size={76}
        width={1400}
      />
      <Title
        from={at("mssql")}
        to={at("spellings", -0.4)}
        text="SQL Server"
        sub="Names in square brackets"
        top={80}
        size={76}
        width={1400}
      />
      <Title
        from={at("spellings")}
        to={at("nine", -0.4)}
        text="One chain, many spellings"
        sub="Each database gets its own."
        top={80}
        size={76}
        width={1400}
      />
      <Title
        from={at("nine", 0.4)}
        to={sceneEnd("dialects") - 0.6}
        text="Nine databases"
        sub="One builder."
        top={190}
        width={560}
      />

      <Title
        from={at("driver")}
        to={at("transaction", -0.5)}
        text="Add a driver"
        sub="Same builder, now it runs."
        width={500}
      />
      <Title
        from={at("transaction")}
        to={at("commit", -0.4)}
        text="In a transaction"
        sub="Harry gets an owl."
        top={100}
        size={72}
        width={560}
      />
      <Title
        from={at("commit")}
        to={at("rollback", -0.4)}
        text="Ok commits"
        sub="Both rows are saved."
        top={100}
        size={72}
        width={560}
      />
      <Title
        from={at("rollback")}
        to={at("decode", -0.5)}
        text="Err rolls back"
        sub="A second Hedwig is refused."
        top={100}
        size={72}
        width={560}
      />
      <Title
        from={at("decode")}
        to={sceneEnd("run") - 0.6}
        text="Rows become structs"
        sub="#[derive(FromRow)]"
        width={500}
      />

      <Title
        from={at("session", 0.4)}
        to={at("create", -0.4)}
        text="A real session"
        sub="Recorded on SQLite."
        width={420}
        size={74}
      />
      <Title
        from={at("create")}
        to={at("migrate", -0.4)}
        text="Plain SQL files"
        sub="An up and a down."
        width={420}
        size={74}
      />
      <Title
        from={at("migrate")}
        to={at("checksum", -0.4)}
        text="Run and check"
        sub="migration:run migration:status"
        width={420}
        size={74}
      />
      <Title
        from={at("checksum")}
        to={at("ask", -0.4)}
        text="It spots edits"
        sub="Checksums catch a changed file."
        width={420}
        size={74}
      />
      <Title
        from={at("ask")}
        to={sceneEnd("cli") - 0.5}
        text="Ask the database"
        sub="kiseri sql"
        width={420}
        size={74}
      />

      <Title
        from={at("notorm")}
        to={sceneEnd("limits") - 0.5}
        text="Good to know"
        sub="Before you depend on it."
        width={620}
      />

      <Logo t={t} from={sceneStart("end") + 0.3} to={999} y={250} width={760} />
      <Centered t={t} from={at("asked", 1)} to={999} y={530} size={56}>
        The SQL you get is the SQL you asked for.
      </Centered>
      <Centered t={t} from={at("github")} to={999} y={665} size={46} tint={color.teal400}>
        github.com/riipandi/kiseri
      </Centered>
      <Centered t={t} from={at("github", 0.5)} to={999} y={745} size={34} tint="#c4cfdd" weight={400}>
        v{cli.version.split(" ")[1]} · MIT or Apache-2.0
      </Centered>

      <Captions />
      <Audio src={staticFile("narration.wav")} />
      <Audio src={staticFile("bed.wav")} />
      <AbsoluteFill style={{ backgroundColor: color.ink, opacity: 1 - ramp(t, 0, 0.8) + ramp(t, 179.4, 0.6) }} />
    </AbsoluteFill>
  );
};
