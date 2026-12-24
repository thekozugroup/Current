import { View } from "nsh";
import type { ThemeResult } from "../../../api/types";
import { type Focusable, Select, textSize } from "../../../ui";

const ALL_POSTS = "all";
/** With larger text there is room beside “Posts” for one short word only. */
const allName = (): string => (textSize() > 13 ? "All" : "All themes");

/** Filters the posts by theme, `null` for all of them. */
export function ThemeSelect(props: {
  themes: ThemeResult[];
  value: string | null;
  onChange: (value: string | null) => void;
  ref?: (field: Focusable) => void;
}) {
  return (
    <View class="min-w-0 flex-1">
      <Select
        label="Theme"
        hideLabel
        testID="theme-filter"
        ref={(field) => props.ref?.(field)}
        options={[{ value: ALL_POSTS, label: allName() }, ...props.themes.map(({ id, title }) => ({ value: id, label: title }))]}
        value={props.value ?? ALL_POSTS}
        onChange={(next) => props.onChange(next === ALL_POSTS ? null : next)}
        placeholder={allName()}
      />
    </View>
  );
}
