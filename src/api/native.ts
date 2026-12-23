import { Current } from "current-native";
import { writeFile } from "fs/promises";
import { pickSavePath, revealPath } from "nsh/desktop";

/** What the interface asks of the system. Tests put a stand-in in its place with `useNative`. */
export interface Native {
  /**
   * Asks where to save `text` with the system's save dialog, under the suggested `fileName`, and writes it
   * there. Resolves with the path, or `null` when the person cancelled.
   */
  saveTextFile: (file: { fileName: string; text: string; kind: string }) => Promise<string | null>;
  /** Shows a file or folder in the file manager. */
  showInFileManager: (path: string) => Promise<void>;
  /** The `current-mcp` program that came with the app, or `null`. */
  mcpServerPath: () => Promise<string | null>;
  /** Whether the app runs as its Flatpak, whose paths other programs cannot use. */
  inFlatpak: () => Promise<boolean>;
}

/** The part of a file name after its last dot. */
const extension = (fileName: string): string => fileName.slice(fileName.lastIndexOf(".") + 1);

let native: Native = {
  saveTextFile: async ({ fileName, text, kind }) => {
    const path = await pickSavePath({
      fileName,
      filters: [{ name: kind, extensions: [extension(fileName)] }],
    });
    if (path !== null) await writeFile(path, text);
    return path;
  },
  showInFileManager: (path) => revealPath(path),
  mcpServerPath: async () => (await Current.mcpServerPath()) ?? null,
  inFlatpak: () => Current.inFlatpak(),
};

/** Puts `next` in the system's place, for tests of the interface. */
export function useNative(next: Partial<Native>): void {
  native = { ...native, ...next };
}

/** Saves `text` where the person chooses. `kind` names the type of file in the dialog, such as "Markdown". */
export const saveTextFile = (file: { fileName: string; text: string; kind: string }): Promise<string | null> =>
  native.saveTextFile(file);
export const showInFileManager = (path: string): Promise<void> => native.showInFileManager(path);
export const mcpServerPath = (): Promise<string | null> => native.mcpServerPath();
export const inFlatpak = (): Promise<boolean> => native.inFlatpak();
