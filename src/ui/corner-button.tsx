import type { ViewRef } from "nsh";
import { Button as BaseButton, type ButtonProps } from "nsh/base";
import { focusRing } from "./styles";
import { Tooltip } from "./tooltip";

/** A small round button on the corner of a card, for a mark of its own. Its words are a tooltip, and name the card when they are read aloud. */
export function CornerButton(
  props: Pick<ButtonProps, "testID" | "hasPopup" | "onPress" | "children"> & {
    label: string;
    spokenLabel: string;
    class: string;
    ref?: (button: ViewRef) => void;
  },
) {
  return (
    <BaseButton
      ref={(button: ViewRef) => props.ref?.(button)}
      testID={props.testID}
      hasPopup={props.hasPopup}
      accessibilityLabel={props.spokenLabel}
      tooltip={<Tooltip label={props.label} />}
      onPress={() => props.onPress?.()}
      class={`size-6 items-center justify-center ${props.class} ${focusRing}`}
    >
      {props.children}
    </BaseButton>
  );
}
