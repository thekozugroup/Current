import { Image, resource, Text, View } from "nsh";
import { request } from "../../api/client";
import { WebLink } from "../../ui";
import appIcon from "../../../assets/icon/hicolor/128x128.png";
import { REPOSITORY } from "./links";

export function AboutSettings() {
  const info = resource(() => request("app/info"));
  return (
    <View class="gap-6">
      <View class="flex-row items-center gap-4">
        <Image src={appIcon} accessibilityLabel="Current's icon" class="-ml-1.5 size-16" />
        <View class="gap-1">
          <Text class="text-lg font-semibold text-foreground">Current</Text>
          <Text class="select-text text-sm text-muted-foreground">{info() ? `Version ${info()!.version}` : ""}</Text>
        </View>
      </View>
      <Text class="text-sm leading-5 text-muted-foreground">
        Current runs a simulated population through a scenario and reports what they decided, how they felt and what they
        talked about. Its results describe simulated people. They are not a forecast of what real people will do.
      </Text>
      <Text class="text-sm leading-5 text-muted-foreground">Free and open source under the MIT licence.</Text>
      <View class="gap-2.5">
        <WebLink label="Source code" url={REPOSITORY} />
        <WebLink label="How the numbers are calculated" url={`${REPOSITORY}/blob/main/docs/metrics.md`} />
        <WebLink label="Report a problem" url={`${REPOSITORY}/issues`} />
        <WebLink label="Licence" url={`${REPOSITORY}/blob/main/LICENSE`} />
      </View>
    </View>
  );
}
