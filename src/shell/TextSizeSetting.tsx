import { tellsTextSize } from "../api/native";
import { SettingRow } from "../pages/settings/parts";
import { setTextSize, textSize, type TextSize } from "../state/preferences";
import { SegmentedControl, type Option } from "../ui";

const sizes: Option<TextSize>[] = [
  { value: "default", label: "Default" },
  { value: "large", label: "Large" },
  { value: "larger", label: "Larger" },
];

/** The size of all text, on a system that does not tell the app the one chosen in its settings. */
export function TextSizeSetting() {
  return (
    <If when={!tellsTextSize()}>
      <SettingRow label="Text size">
        <SegmentedControl label="Text size" options={sizes} value={textSize.get()} onChange={setTextSize} />
      </SettingRow>
    </If>
  );
}
