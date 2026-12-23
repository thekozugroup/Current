/** How people feel, in counts. */
import type { Results, Share } from "../../../api/types";

const moodNames = { positive: "Positive", neutral: "Neutral", negative: "Negative" } as const;
const moods = ["positive", "neutral", "negative"] as const;

/** How many people feel positive, neutral and negative now, and felt so in the first answers. */
export const moodsOf = ({ sentiment }: Results): { name: string; latest: Share; first: Share | null }[] =>
  moods.flatMap((mood) => {
    const latest = sentiment[mood];
    return latest ? [{ name: moodNames[mood], latest, first: sentiment.baseline?.[mood] ?? null }] : [];
  });

/** The emotions people reported, the most common first. */
export const tonesOf = ({ sentiment }: Results) =>
  sentiment.emotions.filter(({ share }) => share.count > 0).sort((a, b) => b.share.count - a.share.count);
