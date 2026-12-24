/** Which of its two kinds a run of the tests is: headless, or with a window of the platform (`--target`). */
import { open, test } from "nsh/test";

/**
 * Finds the kind out before the tests of a file are declared, so that those it cannot take are reported as skipped.
 * Only the headless app can be told what its device reserves. A platform says so before it starts anything.
 */
async function findOut(): Promise<boolean> {
  // The way to the app begins at the test file, which may be in a folder of its own.
  for (const entry of ["./BareApp.tsx", "../BareApp.tsx"]) {
    try {
      await open(entry, { reservedRegions: [] });
      return true;
    } catch (error) {
      if ((error as { code?: string }).code === "ERR_NSH_TEST_UNSUPPORTED") return false;
      if (!String(error).includes("No such file")) throw error;
    }
  }
  throw new Error("BareApp.tsx is neither beside the test file nor one folder above it");
}

export const headless = await findOut();
/** A test that only the headless app can take, such as one that asks it to quit: a platform's run skips it. */
export const headlessTest = headless ? test : test.skip;
/** A test that needs what a platform draws: a headless run skips it. */
export const windowTest = headless ? test.skip : test;
