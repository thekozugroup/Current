import { openUrl, Text } from "nsh";
import { Button as BaseButton } from "nsh/base";
import { ArrowUpRight } from "nsh-icon-lucide";
import { Icon } from "./icon";
import { focusRing } from "./styles";

/** Text that opens a web page in the browser. */
export function WebLink(props: { label: string; url: string }) {
  return (
    <BaseButton
      role="link"
      accessibilityLabel={props.label}
      onPress={() => void openUrl(props.url)}
      class={`group min-h-6 flex-row items-center gap-0.5 self-start rounded-(--radius-tick) ${focusRing}`}
    >
      <Text class="text-sm font-medium text-control group-hover:underline">{props.label}</Text>
      <Icon icon={ArrowUpRight} size={14} class="text-control" />
    </BaseButton>
  );
}
