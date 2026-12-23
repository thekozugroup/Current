import { Text, View } from "nsh";
import { captionText, whole } from "../../../../ui";
import { Cut } from "../../../../viz/Cut";
import { endpointOf, removedEndpoint } from "../../words/run";
import { type FaceProps, SplitFace } from "../parts";

export function RunFace(props: FaceProps) {
  const lines = (): [string, string][] => {
    const { config, model, usage } = props.simulation;
    const planned = props.run.plannedCalls();
    return [
      ["Endpoint", endpointOf(props.simulation) ?? removedEndpoint],
      ["Model", model || config.model || "Not set"],
      ["Tokens in", whole(usage.promptTokens)],
      ["Tokens out", whole(usage.completionTokens)],
      ...(planned === null ? [] : [["Estimated calls", whole(planned)] as [string, string]]),
    ];
  };
  return (
    <SplitFace {...props}>
      {() => (
        <View class="gap-1.5">
          <Each of={lines()} key={([name]) => name}>
            {(line) => (
              <View class="flex-row items-baseline gap-2">
                <Text class={`${captionText} text-muted-foreground`}>{line()[0]}</Text>
                <Cut class={`${captionText} min-w-0 flex-1 text-right tabular-nums text-foreground`}>{line()[1]}</Cut>
              </View>
            )}
          </Each>
        </View>
      )}
    </SplitFace>
  );
}

