import { Text } from "nsh";
import { Tab, Tabs as BaseTabs, Toggle, ToggleGroup } from "nsh/base";
import { menuBar } from "./button";
import type { Option } from "./select";
import { focusRing, Surface, washTransition } from "./styles";
import { grown } from "./text-size";
import { Tooltip } from "./tooltip";

/** The groove the choices lie in. On a sheet in the dark it is cut into it, as the sheet is as light as the groove. */
const track = (): string =>
  `flex-row self-start rounded-(--radius) bg-secondary p-0.5 ${Surface() === "popover" ? "dark:bg-background" : ""}`;
const segment = `group items-center justify-center rounded-(--radius-control) px-3 disabled:opacity-40 ${focusRing}`;

/** The name of a choice, heavier while it is the chosen one. */
function Name(props: { label: string; chosen: boolean }) {
  return (
    <Text class={`text-sm ${props.chosen ? "font-semibold text-foreground" : "text-muted-foreground group-hover:text-foreground"}`}>
      {props.label}
    </Text>
  );
}

/** Switches between the sections of the page below it. */
export function Tabs<K extends string>(props: {
  label: string;
  /** `shortcut` is told on hover and keyboard focus where no menu bar tells it. */
  tabs: (Option<K> & { shortcut?: string })[];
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
            tooltip={tab().shortcut && !menuBar ? <Tooltip label={tab().label} shortcut={tab().shortcut} /> : undefined}
            disabled={tab().disabled}
            onPress={() => props.onChange(tab().value)}
            class={segment}
            style={{ height: grown(24) }}
          >
            <Name label={tab().label} chosen={props.value === tab().value} />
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
            class={`${segment} ${washTransition} aria-pressed:bg-segment aria-pressed:shadow-sm`}
            style={{ height: grown(24) }}
          >
            <Name label={option().label} chosen={props.value === option().value} />
          </Toggle>
        )}
      </Each>
    </ToggleGroup>
  );
}
