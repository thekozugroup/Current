import { isOnPage } from "../state/arrival";
import { providersError, providersState, refreshProviders } from "../state/providers";
import { Button, Notice } from "../ui";

/**
 * Says that the endpoints could not be read, once that is so, and reads them again. The button is gone when that worked, and
 * `focusNext` gives the focus to what is left.
 */
export function EndpointsUnread(props: { focusNext: () => void }) {
  const retry = async (): Promise<void> => {
    await refreshProviders();
    if (providersState() === "ready" && isOnPage()) props.focusNext();
  };
  return (
    <If when={providersState() === "failed"}>
      <Notice tone="danger" message={providersError()?.message ?? "Your endpoints could not be read."}>
        <Button label="Try again" onPress={() => void retry()} />
      </Notice>
    </If>
  );
}
