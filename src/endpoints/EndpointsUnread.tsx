import { providersError, providersState, refreshProviders } from "../state/providers";
import { Button, Notice } from "../ui";

/** Says that the endpoints could not be read, once that is so, and reads them again. */
export function EndpointsUnread() {
  return (
    <If when={providersState() === "failed"}>
      <Notice tone="danger" message={providersError()?.message ?? "Your endpoints could not be read."}>
        <Button label="Try again" onPress={() => void refreshProviders()} />
      </Notice>
    </If>
  );
}
