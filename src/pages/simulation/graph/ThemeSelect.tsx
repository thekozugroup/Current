import { View } from "nsh";
import type { ThemeResult } from "../../../api/types";
import { type Focusable, Select } from "../../../ui";

const ALL_POSTS = "all";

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
        options={[{ value: ALL_POSTS, label: "All posts" }, ...props.themes.map(({ id, title }) => ({ value: id, label: title }))]}
        value={props.value ?? ALL_POSTS}
        onChange={(next) => props.onChange(next === ALL_POSTS ? null : next)}
        placeholder="All posts"
      />
    </View>
  );
}
