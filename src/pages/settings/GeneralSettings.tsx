import { platform, resource, View } from "nsh";
import { normalizeError, request } from "../../api/client";
import { showInFileManager } from "../../api/native";
import { TextSizeSetting } from "../../shell/TextSizeSetting";
import { reportError } from "../../state/library";
import { appearance, setAppearance, type Appearance } from "../../state/preferences";
import { openSample } from "../../state/router";
import { Button, SegmentedControl, type Option } from "../../ui";
import { CopyButton, SettingRow } from "./parts";

const appearances: Option<Appearance>[] = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

/** The system's own name for where files are looked at. */
const SHOW_FOLDER =
  platform.os === "macos" ? "Show in Finder" : platform.os === "windows" ? "Show in File Explorer" : "Show in file manager";

export function GeneralSettings() {
  const info = resource(() => request("app/info"));
  const show = (path: string) =>
    void showInFileManager(path).catch((reason: unknown) => reportError(normalizeError(reason)));
  return (
    <View class="border-t border-border">
      <SettingRow label="Appearance">
        <SegmentedControl label="Appearance" options={appearances} value={appearance.get()} onChange={setAppearance} />
      </SettingRow>
      <TextSizeSetting />
      <SettingRow label="Data folder" hint={info()?.dataDir ?? ""}>
        <View class="flex-row gap-2">
          <CopyButton text={info()?.dataDir ?? ""} label="Copy path" />
          <Button
            label={SHOW_FOLDER}
            disabled={!info()}
            onPress={() => {
              const path = info()?.dataDir;
              if (path) show(path);
            }}
          />
        </View>
      </SettingRow>
      <SettingRow label="Sample space" hint="A finished example. It needs no endpoint.">
        <Button label="Load sample space" onPress={() => void openSample()} />
      </SettingRow>
    </View>
  );
}
