import { resource, Text, View } from "nsh";
import { request } from "../../api/client";
import { inFlatpak, mcpServerPath } from "../../api/native";
import { WebLink } from "../../ui";
import { REPOSITORY } from "./links";
import { clientConfig, serverCommand, shellCommand } from "./mcp";
import { Snippet } from "./parts";

export function McpSettings() {
  const found = resource(async () => {
    const [path, flatpak, { dataDir }] = await Promise.all([mcpServerPath(), inFlatpak(), request("app/info")]);
    return { server: serverCommand({ path, flatpak, dataDir }), missing: !flatpak && path === null };
  });
  return (
    <View class="gap-6">
      <Text class="text-sm leading-5 text-muted-foreground">
        MCP lets an AI agent such as Claude create, run and read simulations in this app. Agents can use your endpoints,
        but not add or change them.
      </Text>
      <If when={found()?.missing}>
        <Snippet
          title="Build the server"
          what="the build command"
          help="Not included in this copy. Run this in the source code."
          text="cargo build --release -p current-mcp"
          note="Then use the path of target/release/current-mcp below."
        />
      </If>
      <If when={found()?.server}>
        {(server) => (
          <>
            <Snippet
              title="Claude Code"
              what="the command for Claude Code"
              help="Run this once in a terminal."
              text={`claude mcp add --transport stdio current -- ${shellCommand(server())}`}
            />
            <Snippet
              title="Codex"
              what="the command for Codex"
              help="Run this once in a terminal."
              text={`codex mcp add current -- ${shellCommand(server())}`}
            />
            <Snippet
              title="Claude Desktop"
              what="the configuration for Claude Desktop"
              help="Add this under Settings, Developer, Edit Config. Then quit and reopen it."
              text={clientConfig(server())}
              note="If the file has “mcpServers”, add only “current” inside it."
            />
            <Text class="text-sm leading-5 text-muted-foreground">
              Any other agent: add a local (stdio) server with the {server().args ? "command and args" : "command"} above.
            </Text>
          </>
        )}
      </If>
      <WebLink label="Read the MCP guide" url={`${REPOSITORY}/blob/main/docs/mcp.md`} />
    </View>
  );
}
