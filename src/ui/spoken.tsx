import { Text } from "nsh";

/** Tells a screen reader what changed on screen without a place of its own to say so. Empty says nothing. */
export function Spoken(props: { text: string }) {
  return (
    <Text role="status" accessibilityLiveRegion="polite" class="absolute size-px overflow-hidden opacity-0">
      {props.text}
    </Text>
  );
}
