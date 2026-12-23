import { Text, View } from "nsh";
import { captionText, decimal, Part, readingWidth } from "../../../ui";
import type { Results } from "../../../api/types";
import { AgreementScale, agreementLine } from "../../../viz/AgreementScale";
import { Cell, DataTable, HeadCell, TableLine } from "../../../viz/DataTable";
import { known, nobodyAnswered } from "../../../viz/format";
import { agreementSteps } from "../../../viz/limits";
import { LineEnds } from "../../../viz/LineEnds";
import { ScoreLine } from "../../../viz/ScoreLine";
import { doubtAbout } from "../words/checks";
import { agreementText } from "../words/reading";
import { Absent, Detail } from "./Detail";
import { Doubt } from "./Responses";

/** From which value to which a word for agreement holds: "0.4 to 0.6". */
const rangeOf = (index: number): string => {
  const next = agreementSteps[index + 1];
  const from = decimal(agreementSteps[index].from, 1);
  return next ? `${from} to ${decimal(next.from, 1)}` : `${from} to ${decimal(1, 1)}`;
};

/** How close people's views are to each other, on its scale and in ordinary words. */
export function Agreement(props: { results: Results }) {
  const consensus = () => props.results.consensus;
  const polarization = () => props.results.polarization;
  return (
    <If when={known(consensus().score)} else={<Absent>{`${nobodyAnswered}.`}</Absent>}>
      {(score) => (
        <Detail>
          <View class="gap-6">
            <View class="gap-3">
              <Text class="text-2xl font-semibold tabular-nums text-foreground">
                {decimal(score().value, 2)}
                <Text class="text-sm font-normal text-muted-foreground">{` ${consensus().label.toLowerCase()}`}</Text>
              </Text>
              <AgreementScale score={score().value} />
            </View>
            <Text class={`${readingWidth} select-text text-sm leading-5 text-foreground`}>
              At 1, everyone holds the same view. At 0, they are split into two opposite halves.
            </Text>
            <If when={consensus().note}>
              {(note) => <Text class={`${readingWidth} select-text text-sm leading-5 text-foreground`}>{note()}</Text>}
            </If>
            <Doubt warning={doubtAbout(props.results, null)} />
            <If when={props.results.opinion.length > 1}>
              <Part title="Over the run">
                <ScoreLine height={96} {...agreementLine(props.results.opinion)} />
                <LineEnds points={props.results.opinion} text={({ consensus }) => agreementText(consensus.score)} />
                <Text class={`${captionText} text-muted-foreground`}>Faint lines mark where the word changes.</Text>
              </Part>
            </If>
            <If when={known(polarization().score)}>
              {(polarized) => (
                <Part title="Polarization">
                  <Text class={`${readingWidth} select-text text-sm leading-5 text-foreground`}>
                    {`${decimal(polarized().value, 2)}, ${polarizationPhrase(polarization().label)}. 0 means no opposing camps, 1 means two equal ones.${polarization().note ? ` ${polarization().note}` : ""}`}
                  </Text>
                </Part>
              )}
            </If>
          </View>
        </Detail>
      )}
    </If>
  );
}

/** The engine's word for a level, which needs a noun in a sentence unless it is a phrase already, as "Two camps" is. */
function polarizationPhrase(label: string): string {
  const word = label.toLowerCase();
  return word.includes(" ") ? word : `${word} polarization`;
}

/** Where each word for agreement holds, with the one of this simulation. */
export function AgreementWords(props: { results: Results }) {
  const isNow = (index: number) => {
    const { score } = props.results.consensus;
    const next = agreementSteps[index + 1]?.from ?? Infinity;
    return score !== null && score >= agreementSteps[index].from && score < next;
  };
  return (
    <If when={props.results.consensus.score !== null}>
      <Part title="Where the word changes">
        <DataTable label="Words for agreement">
          <TableLine head>
            <HeadCell class="flex-1">Word</HeadCell>
            <HeadCell width={120} align="right">Agreement</HeadCell>
          </TableLine>
          <Each of={agreementSteps.map((step, index) => ({ ...step, index })).reverse()} key={({ word }) => word}>
            {(step) => (
              <TableLine>
                <Cell class="flex-1">{`${step().word}${isNow(step().index) ? ", this simulation" : ""}`}</Cell>
                <Cell width={120} align="right">{rangeOf(step().index)}</Cell>
              </TableLine>
            )}
          </Each>
        </DataTable>
      </Part>
    </If>
  );
}
