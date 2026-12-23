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
      <Text class="text-sm leading-5 text-muted-foreground">
        MCP lets an AI agent such as Claude create, run and read simulations in this app. Agents can use your endpoints,
        but not add or change them.
      </Text>
      <If when={found()?.missing}>
        <Snippet
          title="Build the server"
          help="Not included in this copy. Run this in the source code, then use the path of target/release/current-mcp below."
          text="cargo build --release -p current-mcp"
        />
      </If>
      <If when={found()}>
        {(answer) => (
          <>
            <Snippet
              title="Claude Code"
              help="Run this once in a terminal."
              text={`claude mcp add --transport stdio current -- ${shellCommand(answer().server)}`}
            />
            <Snippet
              title="Other clients"
              help="Add this to its configuration file, such as claude_desktop_config.json."
              text={clientConfig(answer().server)}
            />
            <If when={!answer().missing}>
              <Snippet title={answer().flatpak ? "Command" : "Program"} text={[answer().server.command, ...(answer().server.args ?? [])].join(" ")} />
            </If>
          </>
        )}
      </If>
      <WebLink label="Read the MCP guide" url={`${REPOSITORY}/blob/main/docs/mcp.md`} />
    </View>
  );
}
