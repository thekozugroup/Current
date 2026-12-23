import { Text } from "nsh";
import { Tab, Tabs as BaseTabs, Toggle, ToggleGroup } from "nsh/base";
import type { Option } from "./select";
import { focusRing, Surface } from "./styles";

/** The groove the choices lie in. On a sheet in the dark it is cut into it, as the sheet is as light as the groove. */
const track = (): string =>
  `flex-row self-start rounded-(--radius) bg-secondary p-0.5 ${Surface() === "popover" ? "dark:bg-background" : ""}`;
const segment = `group h-6 items-center justify-center rounded-(--radius-control) px-3 disabled:opacity-40 ${focusRing}`;

/** Switches between the sections of the page below it. */
export function Tabs<K extends string>(props: {
  label: string;
  tabs: Option<K>[];
  value: K;
  onChange: (value: K) => void;
}) {
  return (
    <BaseTabs
      orientation="horizontal"
      accessibilityLabel={props.label}
      class={track()}
      indicatorClass="inset-y-0.5 rounded-(--radius-control) bg-segment shadow-sm"
    >
      <Each of={props.tabs} key={(tab) => tab.value}>
        {(tab) => (
          <Tab
            selected={props.value === tab().value}
            disabled={tab().disabled}
            onPress={() => props.onChange(tab().value)}
            class={segment}
          >
            <Text class="text-sm font-medium text-muted-foreground group-hover:text-foreground group-selected:text-foreground">
              {tab().label}
            </Text>
          </Tab>
        )}
      </Each>
    </BaseTabs>
  );
}

/** One of two to four answers, all in view. */
export function SegmentedControl<K extends string>(props: {
  label: string;
  options: Option<K>[];
  value: K;
  onChange: (value: K) => void;
  disabled?: boolean;
}) {
  return (
    <ToggleGroup axis="horizontal" accessibilityLabel={props.label} disabled={props.disabled} class={track()}>
      <Each of={props.options} key={(option) => option.value}>
        {(option) => (
          <Toggle
            pressed={props.value === option().value}
            disabled={option().disabled}
            accessibilityLabel={option().label}
            onChange={() => props.onChange(option().value)}
            class={`${segment} transition-colors duration-[120ms] aria-pressed:bg-segment aria-pressed:shadow-sm motion-reduce:transition-none`}
          >
            <Text class="text-sm font-medium text-muted-foreground group-hover:text-foreground group-aria-pressed:text-foreground">
              {option().label}
            </Text>
          </Toggle>
        )}
      </Each>
    </ToggleGroup>
  );
}
