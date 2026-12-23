import { resource, Text, View } from "nsh";
import { inFlatpak, mcpServerPath } from "../../api/native";
import { WebLink } from "../../ui";
import { Snippet } from "./parts";
import { REPOSITORY } from "./links";

/** Stands for the program's place until the person has it. */
const PLACEHOLDER = "/path/to/current-mcp";

/** How another program starts the server: the program and its arguments. */
interface Command {
  command: string;
  args?: string[];
}

/** The server in the app's Flatpak, started from outside its sandbox. */
const FLATPAK: Command = {
  command: "flatpak",
  args: ["run", "--command=current-mcp", "io.github.thekozugroup.Current"],
};

const clientConfig = (server: Command): string => JSON.stringify({ mcpServers: { current: server } }, null, 2);

/** The path as one word of a shell command. */
const quoted = (path: string): string => (/^[\w./-]+$/.test(path) ? path : `"${path.replace(/(["\\$`])/g, "\\$1")}"`);

const shellCommand = ({ command, args = [] }: Command): string => [quoted(command), ...args].join(" ");

export function McpSettings() {
  const found = resource(async () => {
    const [path, flatpak] = await Promise.all([mcpServerPath(), inFlatpak()]);
    const server: Command = flatpak ? FLATPAK : { command: path ?? PLACEHOLDER };
    return { server, flatpak, missing: !flatpak && path === null };
  });
  return (
    <View class="gap-6">
      <View class="gap-2">
        <Text class="text-sm leading-5 text-muted-foreground">
          The MCP server lets an agent such as Claude create simulations, run them and read the results. It uses the same
          data as this app, so what an agent makes appears in the sidebar.
        </Text>
        <Text class="text-sm leading-5 text-muted-foreground">
          Agents can use the endpoints you added, but cannot add or change one. That happens only here in Settings.
        </Text>
        <If when={found()?.flatpak}>
          <Text class="text-sm leading-5 text-muted-foreground">
            This copy of Current is a Flatpak, so other programs start the server through Flatpak. It then uses the
            Flatpak's own data folder and sees the same spaces and endpoints as the app.
          </Text>
        </If>
      </View>
      <If when={found()?.missing}>
        <Snippet
          title="Build the server"
          help="This copy of Current came without it. Run this in a copy of the source code, then put the path of target/release/current-mcp below."
          text="cargo build --release -p current-mcp"
        />
      </If>
      <If when={found()}>
        {(answer) => (
          <>
            <If when={!answer().missing}>
              <Snippet title={answer().flatpak ? "Command" : "Program"} text={[answer().server.command, ...(answer().server.args ?? [])].join(" ")} />
            </If>
            <Snippet
              title="Claude Code"
              help="Run this once in a terminal."
              text={`claude mcp add --transport stdio current -- ${shellCommand(answer().server)}`}
            />
            <Snippet
              title="Other clients"
              help="Add this to the client's configuration file. Claude Desktop calls it claude_desktop_config.json."
              text={clientConfig(answer().server)}
            />
          </>
        )}
      </If>
      <WebLink label="Read the MCP guide" url={`${REPOSITORY}/blob/main/docs/mcp.md`} />
    </View>
  );
}
