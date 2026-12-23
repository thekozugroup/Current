import { resource, Text, View } from "nsh";
import { request } from "../api/client";
import { appearance, setAppearance, type Appearance } from "../state/preferences";
import { SectionHeader, SegmentedControl, type Option } from "../ui";

const appearances: Option<Appearance>[] = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

/** The app's settings. */
export function SettingsPage() {
  const info = resource(() => request("app/info"));
  return (
    <View class="w-[688px] max-w-full gap-6 px-6 py-4">
      <View class="gap-1">
        <SectionHeader title="General" />
        <View class="h-9 flex-row items-center gap-4">
          <Text class="flex-1 text-sm text-foreground">Appearance</Text>
          <View>
            <SegmentedControl label="Appearance" options={appearances} value={appearance.get()} onChange={setAppearance} />
          </View>
        </View>
      </View>
      <View class="gap-1">
        <SectionHeader title="About" />
        <View class="h-9 flex-row items-center gap-4">
          <Text class="flex-1 text-sm text-foreground">Version</Text>
          <Text class="text-sm text-muted-foreground">{info()?.version ?? ""}</Text>
        </View>
        <View class="h-9 flex-row items-center gap-4">
          <Text class="text-sm text-foreground">Data folder</Text>
          <Text
            class="min-w-0 flex-1 select-text text-right text-sm text-muted-foreground"
            style={{ numberOfLines: 1, textOverflow: "ellipsis-middle" }}
          >
            {info()?.dataDir ?? ""}
          </Text>
        </View>
      </View>
    </View>
  );
}
