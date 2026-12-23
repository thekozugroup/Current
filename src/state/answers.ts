import { cleanup } from "nsh";
import { type ApiError, normalizeError } from "../api/client";

/** Asks, and hands on what comes back, unless its time has passed. Resolves either way. */
type Ask = <T>(ask: () => Promise<T>, arrived: (answer: T) => void, failed: (error: ApiError) => void) => Promise<void>;

export interface Newest extends Ask {
  /** Drops the answer that is on its way, when nothing is asked in its place. */
  drop: () => void;
}

/**
 * Lets only the answer to the newest question through, and none once the component that calls this is gone.
 * For what belongs to a choice: the answer about an earlier one is of no use.
 */
export function createNewest(): Newest {
  let newest = 0;
  const drop = (): void => void newest++;
  cleanup(drop);
  const ask: Ask = async (question, arrived, failed) => {
    drop();
    const own = newest;
    await answered(question, arrived, failed, () => own === newest);
  };
  return Object.assign(ask, { drop });
}

/**
 * Lets an answer through unless one to a later question came first. For a list that is read again and again:
 * each answer is newer than what is on screen, so a slow one still helps. It lasts as long as the app.
 */
export function createInOrder(): Ask {
  let asked = 0;
  let shown = 0;
  return async (question, arrived, failed) => {
    const own = ++asked;
    await answered(question, arrived, failed, () => {
      if (own < shown) return false;
      shown = own;
      return true;
    });
  };
}

async function answered<T>(
  question: () => Promise<T>,
  arrived: (answer: T) => void,
  failed: (error: ApiError) => void,
  counts: () => boolean,
): Promise<void> {
  let answer: T;
  try {
    answer = await question();
  } catch (reason) {
    if (counts()) failed(normalizeError(reason));
    return;
  }
  if (counts()) arrived(answer);
}
