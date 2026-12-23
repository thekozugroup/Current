import type { PostView } from "../../../api/types";
import { counted } from "../../../viz/format";

/** What a post drew from others, in words. */
export const drewText = ({ replies, agrees, disagrees }: PostView): string =>
  [counted(replies, "reply", "replies"), counted(agrees + disagrees, "reaction", "reactions")].join(", ");
