import type { App } from "nsh/test";
import type { ConfigDraft, Outcome } from "../../src/api/types";
import { still } from "../shoot";

/** Types into the field with a label. */
export const typeInto = (app: App, label: string, text: string): Promise<void> => app.type(`label:${label}`, text);

/** Fills the form in with a whole scenario, the way someone would. */
export async function fillScenario(app: App): Promise<void> {
  await typeInto(app, "Name (optional)", "Library closes on Mondays");
  await typeInto(
    app,
    "What do you want to find out?",
    "How will residents react if the town library closes on Mondays to stay open until 9 pm on Thursdays?",
  );
  await typeInto(
    app,
    "Background (optional)",
    "The library is open Monday to Saturday from 10 am to 6 pm. About 400 people visit on a Monday. The budget and the number of staff stay the same.",
  );
  await app.press("role:button[Add factor]");
  await typeInto(app, "Name of factor 1", "Closed day");
  await typeInto(app, "Value of Closed day", "Monday");
  await app.press("role:button[Add factor]");
  await typeInto(app, "Name of factor 2", "Late opening");
  await typeInto(app, "Value of Late opening", "Thursday until 9 pm");
  await app.press("role:button[Add note to Late opening]");
  await typeInto(app, "Note on Late opening", "Asked for in last year’s survey");
  await app.press("role:button[Add segment]");
  await typeInto(app, "Name of segment 1", "Working parents");
  await typeInto(app, "Description of Working parents", "Can only come after work or on Saturdays with their children.");
  await app.press("role:button[Add segment]");
  await typeInto(app, "Name of segment 2", "Retired regulars");
  await typeInto(app, "Description of Retired regulars", "Read the papers there most mornings and meet friends.");
  await app.press("role:button[Add outcome]");
  await typeInto(app, "Question to ask in outcome 1", "What will you do on Mondays?");
  await typeInto(app, "Option 1 of outcome 1", "Come on another day");
  await typeInto(app, "Option 2 of outcome 1", "Use another library");
  await app.press("role:button[Add option to outcome 1]");
  await typeInto(app, "Option 3 of outcome 1", "Stop going");
  await app.press("role:button[Add event]");
  await typeInto(app, "What happens in event 1", "The council publishes the visitor numbers for each day of the week.");
}

/** Waits for the form to say `message` about what keeps it from running, and to stand at the first field with a problem. */
export async function refused(app: App, message: string): Promise<void> {
  await app.waitFor(message);
  await still(app);
}

/** An outcome with a choice of answers, for a setup that is saved already. */
export const choice = (id: string, prompt: string, options: string[]): Outcome => ({
  id,
  kind: "choice",
  prompt,
  options,
  scaleMin: null,
  scaleMax: null,
  minLabel: null,
  maxLabel: null,
});

/** The name and the setup of the same scenario saved as a draft. */
export const LIBRARY = "Library closes on Mondays";
export const libraryDraft: ConfigDraft = {
  question: "How will residents react if the town library closes on Mondays to stay open until 9 pm on Thursdays?",
  context:
    "The library is open Monday to Saturday from 10 am to 6 pm. About 400 people visit on a Monday. The budget and the number of staff stay the same.",
  factors: [
    { id: "f1", name: "Closed day", value: "Monday", note: null },
    { id: "f2", name: "Late opening", value: "Thursday until 9 pm", note: "Asked for in last year’s survey" },
  ],
  population: {
    size: 24,
    segments: [
      { id: "s1", name: "Working parents", description: "Can only come after work or on Saturdays with their children.", share: 50 },
      { id: "s2", name: "Retired regulars", description: "Read the papers there most mornings and meet friends.", share: 50 },
    ],
  },
  outcomes: [choice("o1", "What will you do on Mondays?", ["Come on another day", "Use another library", "Stop going"])],
  events: [{ id: "e1", round: 3, content: "The council publishes the visitor numbers for each day of the week." }],
};

/** Opens a draft of the sample's first space, once its estimate is in. */
export async function openDraft(app: App, name: string): Promise<void> {
  await app.press("label:Expand Pricing changes");
  await app.press(`role:treeitem[${name}]`);
  await app.waitFor("text:/^About .* model calls/");
}
