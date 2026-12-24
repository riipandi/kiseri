import "@fontsource-variable/geom/wght.css";
import "@fontsource-variable/jetbrains-mono/wght.css";
import { continueRender, delayRender } from "remotion";

export const color = {
  teal400: "#2dd4bf",
  teal500: "#14b8a6",
  ink: "#0b0f14",
  paper: "#f1f5f9",
  muted: "#93a1b5",
  sun: "#ffd84d",
  error: "#ff8f8f",
};

export const sans = '"Geom Variable", sans-serif';
export const mono = '"JetBrains Mono Variable", monospace';

const fonts = delayRender("Loading fonts");
Promise.all([400, 500, 600, 700].flatMap((w) => [sans, mono].map((f) => document.fonts.load(`${w} 40px ${f}`)))).then(
  (loaded) => {
    if (loaded.some((faces) => faces.length === 0)) throw new Error("A font did not load");
    continueRender(fonts);
  },
);
