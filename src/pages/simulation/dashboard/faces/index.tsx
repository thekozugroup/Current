import type { JSX } from "nsh";
import type { WidgetKind } from "../layout";
import { type FaceProps, FigureFace } from "../parts";
import { ActivityFace } from "./Activity";
import { AgreementFace } from "./Agreement";
import { ChangedFace } from "./Changed";
import { ChecksFace } from "./Checks";
import { DecisionsFace } from "./Decisions";
import { OpinionFace } from "./Opinion";
import { PostsFace } from "./Posts";
import { ReportFace } from "./Report";
import { RunFace } from "./Run";
import { SegmentsFace } from "./Segments";
import { SentimentFace } from "./Sentiment";
import { SupportFace } from "./Support";
import { ThemesFace } from "./Themes";
import { ToneFace } from "./Tone";
import { VoicesFace } from "./Voices";

/** What the medium and large widgets draw. The small ones are all a `FigureFace`. */
const faces: Record<WidgetKind, (props: FaceProps) => JSX.Element> = {
  support: SupportFace,
  sentiment: SentimentFace,
  agreement: AgreementFace,
  changed: ChangedFace,
  opinion: OpinionFace,
  decisions: DecisionsFace,
  themes: ThemesFace,
  tone: ToneFace,
  segments: SegmentsFace,
  voices: VoicesFace,
  posts: PostsFace,
  activity: ActivityFace,
  trust: ChecksFace,
  report: ReportFace,
  run: RunFace,
};

/** What a widget shows under its title. */
export function Face(props: Omit<FaceProps, "results"> & { results: FaceProps["results"] | null }) {
  return (
    <If
      when={props.widget.size === "small" ? null : props.results}
      else={
        <FigureFace widget={props.widget} simulation={props.simulation} results={props.results} drop={props.drop} width={props.room.width} />
      }
    >
      {(results) => <Drawn {...props} results={results()} />}
    </If>
  );
}

function Drawn(props: FaceProps) {
  // A widget that takes another size is a new widget, so what it is does not change here.
  const Kind = faces[props.widget.kind];
  return <Kind {...props} />;
}
