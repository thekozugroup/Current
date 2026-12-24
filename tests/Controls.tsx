/** Every shared control in its states, for the pictures of `screens.test.tsx`. */
import { mount, signal, Text, View, type JSX, type ViewRef } from "nsh";
import { Window } from "nsh/desktop";
import { Ellipsis, Plus, Search, X } from "nsh-icon-lucide";
import type { SimulationStatus } from "../src/api/types";
import {
  Button,
  CornerButton,
  grown,
  Icon,
  IconButton,
  Input,
  Keycap,
  Menu,
  NumberField,
  RoundTicks,
  Row,
  SectionHeader,
  SegmentedControl,
  Select,
  StatusDot,
  statusNames,
  Switch,
  Tabs,
} from "../src/ui";

const statuses: SimulationStatus[] = ["draft", "running", "completed", "failed", "cancelled"];
const nothing = () => {};

function Group(props: { title: string; children: JSX.Element }) {
  return (
    <View class="gap-2">
      <SectionHeader title={props.title} />
      {props.children}
    </View>
  );
}

function Controls() {
  const text = signal("Raise the monthly plan to $49");
  const model = signal<string | null>("large");
  const kind = signal("choice");
  const tab = signal("overview");
  const on = signal(true);
  const off = signal(false);
  const removed = signal(false);
  let corner: ViewRef | undefined;
  return (
    <View class="flex-1 flex-row gap-8 bg-background p-6">
      <View testID="column-0" class="gap-5" style={{ width: grown(340) }}>
        <Group title="Buttons">
          <View class="flex-row flex-wrap gap-2">
            <Button label="Run simulation" look="primary" onPress={nothing} />
            <Button label="Test connection" shortcut="mod+t" onPress={nothing} />
            <Button label="Hovered" look="quiet" onPress={nothing} />
          </View>
          <View class="flex-row flex-wrap gap-2">
            <Button label="Run simulation" look="primary" disabled onPress={nothing} />
            <Button label="Add factor" icon={Plus} disabled onPress={nothing} />
            <Button label="Delete space" look="destructive" onPress={nothing} />
          </View>
          <View class="flex-row items-center gap-2">
            <IconButton icon={Plus} label="Add" onPress={nothing} />
            <IconButton icon={Search} label="Find" disabled onPress={nothing} />
            <Menu
              trigger={<IconButton icon={Ellipsis} label="More" hasPopup />}
              entries={[{ label: "Rename…", onSelect: nothing }]}
            />
            <Keycap keys="mod+n" />
          </View>
        </Group>
        <Group title="Fields">
          <Input label="Name" value={text()} onChange={text.set} hint="Shown in the sidebar." />
          <Input label="Base URL" value="localhost" onChange={nothing} error="Enter a full URL, for example https://api.example.com/v1." />
          <Input label="Background" value="" onChange={nothing} placeholder="Paste the announcement" lines={4} />
          <Input label="Endpoint" value="Cannot be changed" onChange={nothing} disabled />
          <NumberField label="Lowest" hideLabel value={9} onChange={nothing} marked spokenHint="The lowest value is above the highest" />
        </Group>
      </View>
      <View testID="column-1" class="gap-5" style={{ width: grown(340) }}>
        <Group title="Choices">
          <Select
            label="Model"
            placeholder="Choose a model"
            options={[
              { value: "small", label: "Small" },
              { value: "large", label: "Large" },
              { value: "offline", label: "Not available", disabled: true },
            ]}
            value={model()}
            onChange={model.set}
          />
          <SegmentedControl
            label="Outcome kind"
            options={[
              { value: "choice", label: "Choice" },
              { value: "scale", label: "Scale" },
              { value: "open", label: "Open" },
            ]}
            value={kind()}
            onChange={kind.set}
          />
          <Tabs
            label="Views"
            tabs={[
              { value: "overview", label: "Overview" },
              { value: "simulation", label: "Simulation", shortcut: "mod+2" },
            ]}
            value={tab()}
            onChange={tab.set}
          />
          <Switch label="Use a fixed seed" hint="Runs draw the same network." checked={on()} onChange={on.set} />
          <Switch label="Suggest segments" checked={off()} onChange={off.set} />
          <Switch label="Not available" checked disabled onChange={nothing} />
        </Group>
      </View>
      <View testID="column-2" class="gap-5" style={{ width: grown(300) }}>
        <Group title="Status">
          <Each of={statuses}>
            {(status) => (
              <View class="flex-row items-center gap-2">
                <StatusDot status={status()} />
                <Text class="text-sm text-foreground">{statusNames[status()]}</Text>
              </View>
            )}
          </Each>
          <View class="flex-row items-center gap-2">
            <StatusDot status="running" endUnsaved />
            <Text class="text-sm text-foreground">Not saved yet</Text>
          </View>
        </Group>
        <Group title="Rounds">
          <RoundTicks size="page" progress={{ round: 4, totalRounds: 8 }} />
          <RoundTicks progress={{ round: 4, totalRounds: 8 }} />
          <RoundTicks progress={{ round: 13, totalRounds: 20 }} />
        </Group>
        <Group title="Rows">
          <Row icon={Search} label="Search" onPress={nothing} />
          <Row icon={Plus} label="Selected" selected onPress={nothing} />
          <Row label="Raise the monthly plan to $49 for everyone" detail="Pricing changes" onPress={nothing} />
        </Group>
        <Group title="Corner of a card">
          <View class="flex-row items-center gap-2">
            <CornerButton ref={(button) => (corner = button)} label="Remove" spokenLabel="Remove Support" class="rounded-full bg-muted" onPress={() => removed.set(true)}>
              <Icon icon={X} size={12} />
            </CornerButton>
            <Button label="Go to the corner" onPress={() => corner?.focus()} />
            <If when={removed()}>
              <Text class="text-sm text-foreground">Removed</Text>
            </If>
          </View>
        </Group>
      </View>
    </View>
  );
}

mount(() => <Window id="main">{() => <Controls />}</Window>);
