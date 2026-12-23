import { Text } from "nsh";
import { captionText } from "./styles";

/** What an endpoint itself said about a failure, introduced as its words and not the app's. */
export const remoteSays = (text: string): string => `The endpoint answered: “${text}”`;

/** An endpoint's own words, on a quiet line under the app's message about the same failure. Nothing when it said nothing. */
export function RemoteText(props: { text: string | null | undefined }) {
  return (
    <If when={props.text}>
      {(text) => <Text class={`select-text ${captionText} text-subtle-foreground`}>{remoteSays(text())}</Text>}
    </If>
  );
}
