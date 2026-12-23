/** How another program starts the MCP server, in the words of each client. Nothing here draws or asks the core. */

/** The server's program and its arguments. */
export interface Command {
  command: string;
  args?: string[];
}

/** Stands for the program's place until the person has it. */
const PLACEHOLDER = "/path/to/current-mcp";

/** The server in the app's Flatpak, started from outside its sandbox. */
const FLATPAK = ["run", "--command=current-mcp", "io.github.thekozugroup.Current"];

/** Where the app and the server keep their data unless told otherwise. */
const USUAL_FOLDERS = [
  /^(\/home\/[^/]+|\/root)\/\.local\/share\/current$/,
  /^\/home\/[^/]+\/\.var\/app\/io\.github\.thekozugroup\.Current\/data\/current$/,
  /^\/Users\/[^/]+\/Library\/Application Support\/Current$/,
  /^[A-Z]:\\Users\\[^\\]+\\AppData\\Roaming\\Current\\data$/i,
];

/**
 * The command that opens the data the app shows. It names the folder unless that surely is the usual one: a client
 * does not know what the app was started with.
 */
export function serverCommand(app: { path: string | null; flatpak: boolean; dataDir: string }): Command {
  const folder = USUAL_FOLDERS.some((usual) => usual.test(app.dataDir)) ? [] : ["--data-dir", app.dataDir];
  const args = [...(app.flatpak ? FLATPAK : []), ...folder];
  return { command: app.flatpak ? "flatpak" : (app.path ?? PLACEHOLDER), ...(args.length > 0 ? { args } : {}) };
}

/** The configuration file of a client that has no other server. */
export const clientConfig = (server: Command): string => JSON.stringify({ mcpServers: { current: server } }, null, 2);

/** Text as one word of a shell command. */
const quoted = (text: string): string =>
  /^[\w./:=-]+$/.test(text) ? text : `"${text.replace(/(["\\$`])/g, "\\$1")}"`;

export const shellCommand = ({ command, args = [] }: Command): string => [command, ...args].map(quoted).join(" ");
