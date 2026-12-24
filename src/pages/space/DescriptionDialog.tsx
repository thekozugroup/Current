import { signal } from "nsh";
import { LIMITS } from "../../api/limits";
import type { Space } from "../../api/types";
import { describeSpace } from "../../state/library";
import { Dialog, Input, whole } from "../../ui";

const described = signal<Space | null>(null);
const draft = signal("");

export function askToDescribeSpace(space: Space): void {
  draft.set(space.description);
  described.set(space);
}

/** Changes what the page of a space says under its name. Without a word it says nothing. */
export function DescriptionDialog() {
  const length = () => [...draft().trim()].length;
  const tooLong = () => length() > LIMITS.spaceDescription;
  return (
    <Dialog
      testID="describe-space"
      open={described() !== null}
      onClose={() => described.set(null)}
      title="Space description"
      action="Save"
      actionDisabled={tooLong()}
      hasField
      onAction={() => {
        const space = described();
        described.set(null);
        if (space && draft().trim() !== space.description) void describeSpace(space.id, draft().trim());
      }}
    >
      <Input
        label="Description"
        hideLabel
        testID="space-description"
        lines={5}
        placeholder="What this space is about"
        error={tooLong() ? `Use at most ${whole(LIMITS.spaceDescription)} characters. This has ${whole(length())}.` : undefined}
        value={draft()}
        onChange={(text) => draft.set(text)}
      />
    </Dialog>
  );
}
