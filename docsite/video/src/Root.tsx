import { Composition } from "remotion";
import timeline from "./generated/timeline.json";
import { Explainer } from "./Explainer";

export const RemotionRoot: React.FC = () => (
  <Composition
    id="KiseriExplainer"
    component={Explainer}
    durationInFrames={timeline.duration * 60}
    fps={60}
    width={1920}
    height={1080}
  />
);
