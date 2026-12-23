import { resource, View } from "nsh";
import { normalizeError, request } from "../../api/client";
import { showInFileManager } from "../../api/native";
import { loadSample, reportError } from "../../state/library";
import { appearance, setAppearance, type Appearance } from "../../state/preferences";
import { openSimulation } from "../../state/router";
import { Button, SegmentedControl, type Option } from "../../ui";
import { CopyButton, SettingRow } from "./parts";

const appearances: Option<Appearance>[] = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

async function openSample(): Promise<void> {
  const sample = await loadSample();
  if (sample) openSimulation(sample.simulationId);
}

export function GeneralSettings() {
  const info = resource(() => request("app/info"));
  const show = (path: string) =>
    void showInFileManager(path).catch((reason: unknown) => reportError(normalizeError(reason)));
  return (
    <View class="border-t border-border">
      <SettingRow label="Appearance">
        <SegmentedControl label="Appearance" options={appearances} value={appearance.get()} onChange={setAppearance} />
      </SettingRow>
      <SettingRow label="Data folder" hint={info()?.dataDir ?? ""}>
        <View class="flex-row gap-2">
          <CopyButton text={info()?.dataDir ?? ""} label="Copy path" />
          <Button
            label="Show in file manager"
            disabled={!info()}
            onPress={() => {
              const path = info()?.dataDir;
              if (path) show(path);
            }}
          />
        </View>
      </SettingRow>
      <SettingRow label="Sample space" hint="A finished simulation, written by hand, to look around in. It needs no key.">
        <Button label="Load sample space" onPress={() => void openSample()} />
      </SettingRow>
    </View>
  );
}
