import type { App } from "nsh/test";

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
  await typeInto(app, "Question to ask", "What will you do on Mondays?");
  await typeInto(app, "Option 1", "Come on another day");
  await typeInto(app, "Option 2", "Use another library");
  await app.press("role:button[Add option]");
  await typeInto(app, "Option 3", "Stop going");
  await app.press("role:button[Add event]");
  await typeInto(app, "What happens in event 1", "The council publishes the visitor numbers for each day of the week.");
}

/**
 * Waits for the form to say `message` about what keeps it from running, and to stand still again. It scrolls to the
 * first field with a problem then, and a press during that would land where its field was a moment ago.
 */
export async function refused(app: App, message: string): Promise<void> {
  await app.waitFor(message);
  const place = (): number | undefined => app.layout("id:setup-question")?.y;
  for (let before = place(), still = 0; still < 3; ) {
    await app.wait(100);
    const now = place();
    still = now === before ? still + 1 : 0;
    before = now;
  }
}
