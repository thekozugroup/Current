import { Scroll, View } from "nsh";
import { setSettingsSection, settingsSection, type SettingsSection } from "../state/router";
import { Tabs, type Option } from "../ui";
import { AboutSettings } from "./settings/AboutSettings";
import { EndpointsSettings } from "./settings/EndpointsSettings";
import { GeneralSettings } from "./settings/GeneralSettings";
import { McpSettings } from "./settings/McpSettings";

const sections: Option<SettingsSection>[] = [
  { value: "endpoints", label: "Endpoints" },
  { value: "general", label: "General" },
  { value: "mcp", label: "MCP server" },
  { value: "about", label: "About" },
];

/** The app's settings, one section at a time. */
export function SettingsPage() {
  return (
    <Scroll class="flex-1">
      <View class="mx-auto w-[688px] max-w-full gap-6 px-6 pb-8 pt-4">
        <Tabs label="Settings sections" tabs={sections} value={settingsSection()} onChange={setSettingsSection} />
        <View role="tabpanel">
          <If when={settingsSection() === "endpoints"}>
            <EndpointsSettings />
          </If>
          <If when={settingsSection() === "general"}>
            <GeneralSettings />
          </If>
          <If when={settingsSection() === "mcp"}>
            <McpSettings />
          </If>
          <If when={settingsSection() === "about"}>
            <AboutSettings />
          </If>
        </View>
      </View>
    </Scroll>
  );
}
