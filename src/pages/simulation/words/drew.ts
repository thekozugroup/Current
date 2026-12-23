import type { NotablePost, NotableReason } from "../../../api/types";
import { counted } from "../../../ui/numbers";

/** What a post or a person drew from others, in words. What there was none of is not named. */
export const drewText = ({ replies, agrees, disagrees }: Pick<NotablePost, "replies" | "agrees" | "disagrees">, between = ", "): string =>
  [
    replies > 0 && counted(replies, "reply", "replies"),
    agrees > 0 && counted(agrees, "agreement", "agreements"),
    disagrees > 0 && counted(disagrees, "disagreement", "disagreements"),
  ].filter(Boolean).join(between) || "no responses";

/** What a post has more of than any other, and its count. Those that follow by their score stand out in nothing. */
const mosts: Record<NotableReason, { name: string; count: (post: NotablePost) => number } | null> = {
  mostReplies: { name: "Most replies", count: ({ replies }) => replies },
  mostAgreement: { name: "Most agreement", count: ({ agrees }) => agrees },
  mostDisagreement: { name: "Most disagreement", count: ({ disagrees }) => disagrees },
  nextByScore: null,
};

/** Why a post is listed: "Most replies". */
export const reasonName = ({ reason }: NotablePost): string | null => mosts[reason]?.name ?? null;

/** The same on one short line, with the count: "most replies, 3". */
export function reasonText(post: NotablePost): string {
  const most = mosts[post.reason];
  return most ? `${most.name.toLowerCase()}, ${most.count(post)}` : counted(post.replies + post.agrees + post.disagrees, "response", "responses");
}
