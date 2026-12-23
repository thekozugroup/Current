import { Text, View, type JSX } from "nsh";
import { Button as BaseButton, Collapsible } from "nsh/base";
import { ChevronRight } from "nsh-icon-lucide";
import { Icon } from "./icon";
import { focusRing } from "./styles";

/** A titled region that opens and closes. What is inside keeps its state while closed. */
export function Disclosure(props: {
  title: string;
  /** One line on what is inside, shown while it is closed too. */
  summary?: string;
  open: boolean;
  onChange: (open: boolean) => void;
  /** `section` for a part of a page, `field` for one of a form's smaller groups. */
  size?: "section" | "field";
  content: JSX.Element;
}) {
  return (
    <Collapsible open={props.open} class="self-stretch" content={props.content}>
      <BaseButton
        accessibilityLabel={props.title}
        accessibilityState={{ expanded: props.open }}
        onPress={() => props.onChange(!props.open)}
        class={`group flex-row gap-2 self-start rounded-(--radius-control) ${props.size === "field" ? "min-h-6 items-center" : "items-start"} ${focusRing}`}
      >
        <View
          class={`transition-transform duration-[180ms] group-aria-expanded:rotate-90 motion-reduce:transition-none ${props.size === "field" ? "" : "pt-0.5"}`}
        >
          <Icon icon={ChevronRight} />
        </View>
        <View class="gap-1">
          <Text
            role={props.size === "field" ? undefined : "header"}
            class={`text-foreground ${props.size === "field" ? "text-sm font-medium" : "text-base font-semibold"}`}
          >
            {props.title}
          </Text>
          <If when={!!props.summary}>
            <Text class="text-sm leading-5 text-muted-foreground">{props.summary}</Text>
          </If>
        </View>
      </BaseButton>
    </Collapsible>
  );
}
