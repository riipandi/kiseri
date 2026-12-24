import React from "react";
import { color, mono } from "./theme";

type Token = [text: string, color: string];

const rustTokens =
  /("[^"\n]*"|#\[[^\n]*\]|\b(?:let|async|await|Ok|struct)\b|\b(?:i64|String|Error|Wizard|Kiseri|Sqlite\w+)\b|\b[a-z_][a-z0-9_]*!?(?=\(|::<)|\b\d+\b)/g;
const sqlTokens =
  /("[^"]*"|`[^`]*`|\[[^\]]*\]|\$\d+|@P\d+|\{p\d+:\w+\}|\?|\b(?:select|as|from|inner join|on|where|order by)\b)/g;

const rustColor = (text: string) => {
  if (text.startsWith('"')) return "#f5d98b";
  if (/^(let|async|await|Ok|struct)$/.test(text)) return "#8fb8ff";
  if (text.startsWith("#[")) return "#c3a6ff";
  if (/^([A-Z]|i64$)/.test(text)) return "#c3a6ff";
  return color.teal400;
};

const sqlColor = (text: string) => {
  if (/^["`[]/.test(text)) return color.paper;
  if (/^[$@{?]/.test(text)) return color.sun;
  return "#8fb8ff";
};

const tokenize = (source: string, language: "rust" | "sql"): Token[] =>
  source
    .split(language === "rust" ? rustTokens : sqlTokens)
    .map((text, i) => [text, i % 2 ? (language === "rust" ? rustColor(text) : sqlColor(text)) : "#b8c4d4"] as Token);

/** Starts each clause on its own line. Only whitespace changes; the text stays what Kiseri compiled. */
export const breakClauses = (sql: string) => sql.replace(/ (from|inner join|on|where|order by) /g, "\n$1 ");

export const Code: React.FC<{
  readonly source: string;
  readonly language: "rust" | "sql";
  readonly size: number;
  /** How many characters are visible. */
  readonly shown?: number;
  readonly cursor?: boolean;
  /** Line numbers, from 0, that stay bright while the others dim by `focus` (0 to 1). */
  readonly lines?: number[];
  readonly focus?: number;
  /** Marks tokens that match, with the strength `markAmount`. */
  readonly mark?: RegExp;
  readonly markAmount?: number;
}> = ({ source, language, size, shown = Infinity, cursor, lines = [], focus = 0, mark, markAmount = 0 }) => {
  let used = 0;
  const rows = source.split("\n");
  return (
    <div
      style={{
        fontFamily: mono,
        fontSize: size,
        lineHeight: 1.55,
        fontWeight: 500,
        whiteSpace: "pre",
        fontVariantLigatures: "none",
      }}
    >
      {rows.map((row, r) => {
        const start = used;
        used += row.length + 1;
        const bright = lines.includes(r);
        let column = start;
        return (
          <div key={r} style={{ opacity: bright ? 1 : 1 - 0.68 * focus, position: "relative", minHeight: size * 1.55 }}>
            {bright && focus > 0 ? (
              <div
                style={{
                  position: "absolute",
                  inset: "0 -18px",
                  borderLeft: `4px solid ${color.teal400}`,
                  background: "rgba(45,212,191,0.11)",
                  opacity: focus,
                }}
              />
            ) : null}
            {tokenize(row, language).map(([text, tint], i) => {
              const visible = text.slice(0, Math.max(0, shown - column));
              column += text.length;
              const marked = mark && markAmount > 0 && mark.test(text);
              return (
                <span
                  key={i}
                  style={{
                    position: "relative",
                    color: tint,
                    ...(marked
                      ? {
                          background: `rgba(255,216,77,${0.24 * markAmount})`,
                          boxShadow: `0 0 0 4px rgba(255,216,77,${0.24 * markAmount})`,
                          borderRadius: 3,
                        }
                      : null),
                  }}
                >
                  {visible}
                </span>
              );
            })}
            {cursor && shown >= start && shown < start + row.length + 1 ? (
              <span
                style={{
                  display: "inline-block",
                  width: size * 0.55,
                  height: size * 1.1,
                  marginRight: -size,
                  background: color.teal400,
                  verticalAlign: "-18%",
                }}
              />
            ) : null}
          </div>
        );
      })}
    </div>
  );
};
