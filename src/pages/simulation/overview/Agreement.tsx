import { Text, View } from "nsh";
import { captionText, decimal } from "../../../ui";
import type { Results } from "../../../api/types";
import { AgreementScale, agreementLine, agreementSteps } from "../../../viz/AgreementScale";
import { Cell, DataTable, HeadCell, TableLine } from "../../../viz/DataTable";
import { nobodyAnswered } from "../../../viz/format";
import { ScoreLine } from "../../../viz/ScoreLine";
import { LineEnds } from "../dashboard/parts";
import { agreementText } from "../dashboard/readings";
import { Absent, Detail, Part } from "./Detail";

/** From which value to which a word for agreement holds: "0.4 to 0.6". */
const rangeOf = (index: number): string => {
  const next = agreementSteps[index + 1];
  const from = decimal(agreementSteps[index].from, 1);
  return next ? `${from} to ${decimal(next.from, 1)}` : `${from} to ${decimal(1, 1)}`;
};

/** How close people's views are to each other, on its scale and in ordinary words. */
export function Agreement(props: { results: Results }) {
  const { consensus } = props.results;
  const polarization = () => props.results.polarization;
  const isNow = (index: number) => {
    const { score } = props.results.consensus;
    const next = agreementSteps[index + 1]?.from ?? Infinity;
    return score !== null && score >= agreementSteps[index].from && score < next;
  };
  return (
    <If when={props.results.consensus.score !== null} else={<Absent>{`${nobodyAnswered}.`}</Absent>}>
      <Detail>
        <View class="max-w-[640px] gap-6">
          <View class="gap-3">
            <Text class="text-2xl font-semibold tabular-nums text-foreground">
              {decimal(props.results.consensus.score!, 2)}
              <Text class="text-sm font-normal text-muted-foreground">{` ${props.results.consensus.label.toLowerCase()}`}</Text>
            </Text>
            <AgreementScale score={props.results.consensus.score!} />
          </View>
          <Text class="select-text text-sm leading-5 text-foreground">
            At 1, everyone holds the same view. At 0, half of the people are fully for the statement and half fully against it. The number does not say which view it is: people who all oppose something agree too.
          </Text>
          <If when={!!consensus.note}>
            <Text class="select-text text-sm leading-5 text-foreground">{consensus.note!}</Text>
          </If>
          <If when={props.results.opinion.length > 1}>
            <Part title="Over the run">
              <ScoreLine height={96} {...agreementLine(props.results.opinion)} />
              <LineEnds points={props.results.opinion} text={({ consensus }) => agreementText(consensus.score)} />
              <Text class={`${captionText} text-muted-foreground`}>The faint lines are where the word changes.</Text>
            </Part>
          </If>
          <Part title="Where the word changes">
            <DataTable label="Words for agreement">
              <TableLine head>
                <HeadCell class="flex-1">Word</HeadCell>
                <HeadCell class="w-[120px]" align="right">Agreement</HeadCell>
              </TableLine>
              <Each of={[...agreementSteps].map((step, index) => ({ ...step, index })).reverse()} key={({ word }) => word}>
                {(step) => (
                  <TableLine>
                    <Cell class="flex-1">{`${step().word}${isNow(step().index) ? ", this simulation" : ""}`}</Cell>
                    <Cell class="w-[120px]" align="right">{rangeOf(step().index)}</Cell>
                  </TableLine>
                )}
              </Each>
            </DataTable>
          </Part>
          <If when={polarization().score !== null}>
            <Part title="Polarization">
              <Text class="select-text text-sm leading-5 text-foreground">
                {`${decimal(polarization().score!, 2)}, ${polarization().label.toLowerCase()}. It tells whether those who disagree form two camps: 0 means none, 1 means two equal camps at the ends.${polarization().note ? ` ${polarization().note}` : ""}`}
              </Text>
            </Part>
          </If>
        </View>
      </Detail>
    </If>
  );
}
