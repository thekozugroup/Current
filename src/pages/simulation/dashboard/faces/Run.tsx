import { Text, View } from "nsh";
import { providers } from "../../../../state/providers";
import { captionText } from "../../../../ui";
import { Cut } from "../../../../viz/Cut";
import { whole } from "../../../../viz/format";
import { type FaceProps, SplitFace } from "../parts";

export function RunFace(props: FaceProps) {
  const lines = (): [string, string][] => {
    const { config, model, usage } = props.simulation;
    const endpoint = providers().find((provider) => provider.id === config.providerId)?.name;
    const planned = props.run.plannedCalls();
    return [
      ["Endpoint", endpoint ?? "No longer in Settings"],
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

