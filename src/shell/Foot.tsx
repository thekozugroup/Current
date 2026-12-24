import { cleanup, effect, Text, View, type JSX } from "nsh";
import { CircleCheck, X } from "nsh-icon-lucide";
import { staysInWindow } from "../state/arrival";
import { dismissFootMessage, footMessage } from "../state/foot-message";
import { dismissError, isReadError, libraryError, refreshLibrary } from "../state/library";
import { Button, Icon, IconButton, RemoteText } from "../ui";
import { focusPage } from "./page-focus";

/** One thing to know, over the foot of the window, with what to do about it. */
function Bar(props: { role: "alert" | "status"; onDismiss: () => void; focusAfter?: () => boolean; children: JSX.Element }) {
  /** Its buttons go with it, so the focus on one of them would be on nothing. */
  let focused = false;
  const stays = staysInWindow();
  let focusAfter: (() => boolean) | undefined;
  effect(() => {
    focusAfter = props.focusAfter;
  });
  cleanup(() => {
    if (!focused) return;
    setTimeout(() => {
      if (!focusAfter?.()) focusPage();
    }, 0);
  });
  return (
    <View
      role={props.role}
      onFocusIn={() => {
        focused = true;
        stays.onFocusIn();
      }}
      onTouchStart={stays.onTouchStart}
      onFocusOut={() => {
        focused = false;
        stays.onFocusOut();
      }}
      accessibilityLiveRegion={props.role === "alert" ? "assertive" : "polite"}
      class="max-w-[480px] flex-row items-center gap-3 rounded-(--radius-card) border border-border bg-popover py-2 pl-3 pr-2 shadow-lg"
    >
      {props.children}
      <IconButton icon={X} label="Dismiss" onPress={() => props.onDismiss()} />
    </View>
  );
}

/** What went wrong with the last change, until it is dismissed or works, and else what was just done. */
export function Foot() {
  return (
    <View class="absolute inset-x-0 bottom-4 items-center" style={{ pointerEvents: "box-none" }}>
      <If when={libraryError()}>
        {(error) => (
          <Bar role="alert" onDismiss={dismissError}>
            <View class="shrink gap-1">
              <Text class="text-sm text-popover-foreground">{error().message}</Text>
              <RemoteText text={error().remoteText} />
            </View>
            <If when={isReadError()}>
              <Button label="Reload spaces" onPress={() => void refreshLibrary()} />
            </If>
          </Bar>
        )}
      </If>
      <If when={libraryError() === null ? footMessage() : null}>
        {(done) => (
          <Bar role="status" onDismiss={dismissFootMessage} focusAfter={done().focusAfter}>
            <Icon icon={CircleCheck} class="text-success" />
            <Text class="shrink text-sm text-popover-foreground" style={{ numberOfLines: 2 }}>{done().message}</Text>
            <If when={done().action}>
              {(action) => (
                <Button
                  label={action().label}
                  look="quiet"
                  onPress={() => {
                    const act = action().onPress;
                    dismissFootMessage();
                    act();
                  }}
                />
              )}
            </If>
          </Bar>
        )}
      </If>
    </View>
  );
}
