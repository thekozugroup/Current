import { Image, resource, Text, View } from "nsh";
import { request } from "../../api/client";
import { WebLink } from "../../ui";
import appIcon from "../../../assets/icon/hicolor/128x128.png";
import { METRICS_GUIDE, RELEASES, REPOSITORY, REPORT_A_PROBLEM } from "./links";

export function AboutSettings() {
  const info = resource(() => request("app/info"));
  const version = () => {
    const app = info();
    return app ? `Version ${app.version}` : "";
  };
  return (
    <View class="gap-6">
      <View class="flex-row items-center gap-4">
        <Image src={appIcon} accessibilityLabel="Current’s icon" class="-ml-1.5 size-16" />
        <View class="gap-1">
          <Text class="text-lg font-semibold text-foreground">Current</Text>
          <Text class="select-text text-sm text-muted-foreground">{version()}</Text>
        </View>
      </View>
      <Text class="text-sm leading-5 text-muted-foreground">
        Current shows how a group of simulated people reacts to a question. It is not a forecast of what real people will
        do.
      </Text>
      <View class="gap-1">
        <WebLink label="See all versions" url={RELEASES} />
        <WebLink label="Source code" url={REPOSITORY} />
        <WebLink label="How the numbers are calculated" url={METRICS_GUIDE} />
        <WebLink label="Report a problem" url={REPORT_A_PROBLEM} />
        <WebLink label="MIT License" url={`${REPOSITORY}/blob/main/LICENSE`} />
      </View>
    </View>
  );
}
