import { Easing, useCurrentFrame, useVideoConfig } from "remotion";
import timeline from "./generated/timeline.json";

type LineId = keyof typeof timeline.lines;
type SceneId = keyof typeof timeline.scenes;

/** When a narration line starts, in seconds. */
export const at = (id: LineId, offset = 0) => timeline.lines[id][0] + offset;
export const sceneStart = (id: SceneId) => timeline.scenes[id][0];
export const sceneEnd = (id: SceneId) => timeline.scenes[id][1];

export const useSeconds = () => useCurrentFrame() / useVideoConfig().fps;

const glide = Easing.bezier(0.6, 0, 0.12, 1);
const settle = Easing.bezier(0.16, 1, 0.3, 1);

const clamp = (x: number) => Math.min(1, Math.max(0, x));

/** 0 before `start`, 1 after `start + length`. */
export const ramp = (t: number, start: number, length = 0.7) => settle(clamp((t - start) / length));

/** 1 between `from` and `to`, faded at both ends. */
export const during = (t: number, from: number, to: number, fade = 0.45) =>
  clamp((t - from) / fade) * (1 - clamp((t - to) / fade));

export type Pose = {
  x: number;
  y: number;
  z: number;
  rx: number;
  ry: number;
  scale: number;
  opacity: number;
};

export type Move = [time: number, pose: Partial<Pose>, length?: number];

const still: Pose = { x: 0, y: 0, z: 0, rx: 0, ry: 0, scale: 1, opacity: 1 };

/**
 * The pose at `t` after a list of moves in time order. Each move adds its difference to the one before,
 * so a move that starts while another still runs bends the path instead of jumping.
 */
export const pose = (t: number, moves: Move[]): Pose => {
  let previous: Pose = { ...still, ...moves[0][1] };
  const result = { ...previous };
  for (const [time, change, length = 1.2] of moves.slice(1)) {
    const next = { ...previous, ...change };
    const k = glide(clamp((t - time) / length));
    for (const key of Object.keys(result) as (keyof Pose)[]) {
      result[key] += (next[key] - previous[key]) * k;
    }
    previous = next;
  }
  // A slow sway shared by every object, so the whole space seems to breathe around the camera.
  result.rx += 0.6 * Math.sin(t * 0.31);
  result.ry += 1.1 * Math.sin(t * 0.23);
  return result;
};
