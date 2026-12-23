import { Current } from "current-native";
import { writeFile } from "fs/promises";
import { Notifications, platform } from "nsh";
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
  /** Whether the system tells the app the text size chosen in its settings. macOS does not. */
  tellsTextSize: () => boolean;
  /** Asks the person to allow notifications, the first time. */
  allowNotifications: () => Promise<void>;
  /** Tells something with the system's notifications, if the person allows them. */
  notify: (news: News) => Promise<void>;
  /** Calls `act` with a notification's `id` when it is pressed, which also brings the app to the front. */
  onNotificationPress: (act: (id: string) => void) => void;
}

/** A notification. Another one with the same `id` takes its place. */
export interface News {
  id: string;
  title: string;
  body: string;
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
  tellsTextSize: () => platform.os !== "macos",
  allowNotifications: async () => {
    if ((await Notifications.permission()) === "default") await Notifications.requestPermission();
  },
  notify: async (news) => void (await Notifications.show(news)),
  onNotificationPress: (act) => void Notifications.on("press", ({ id }) => act(id)),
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
export const tellsTextSize = (): boolean => native.tellsTextSize();
/** What a system without notifications answers is no failure of the app: the sidebar's marks tell the same. */
const quietly = (sent: Promise<void>): Promise<void> =>
  sent.catch((reason: unknown) => console.warn("Notifications:", String(reason)));
export const allowNotifications = (): Promise<void> => quietly(native.allowNotifications());
export const notify = (news: News): Promise<void> => quietly(native.notify(news));
export const onNotificationPress = (act: (id: string) => void): void => native.onNotificationPress(act);
