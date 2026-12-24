/**
 * Every sentence of the engine that the fake core says, each once and written as in `crates/current-core/src`, with
 * the same `{}` where a value goes. `node tests/compare-sentences.mjs` finds the ones the engine no longer has.
 */

/** Puts values where a sentence has its braces, from first to last. */
export function fill(sentence: string, ...values: (string | number)[]): string {
  let next = 0;
  return sentence.replace(/\{[^}]*\}/g, () => String(values[next++] ?? ""));
}

/** What keeps a setup from being saved or run. */
export const setup = {
  tooLong: "Shorten {what} to {} characters.",
  people: "Choose between {} and {} people.",
  rounds: "Choose between 0 and {} rounds.",
  temperature: "Choose a temperature between 0 and {}.",
  concurrency: "Choose between 1 and {} requests at once.",
  activeShare: "Choose a share between {:.0}% and 100%.",
  factors: "Use at most {} factors.",
  segments: "Use at most {} segments.",
  outcomes: "Use at most {} outcomes.",
  events: "Use at most {} events.",
  share: "Enter a share between 0 and {}.",
  question: "Write the question you want answered.",
  endpoint: "Choose an endpoint to run on.",
  endpointDeleted: "The endpoint for this simulation was deleted. Choose another one.",
  model: "Choose a model, or set a default model for the endpoint.",
  keyAsModel: "This looks like a key, not a model name. Save keys with the endpoint.",
  factorName: "Name this factor or remove it.",
  factorValue: "Enter a value for this factor or remove it.",
  segmentName: "Name this segment or remove it.",
  segmentTwice: "Give each segment a different name.",
  noShare: "Give at least one segment a share above 0.",
  outcomePrompt: "Write the question for this outcome or remove it.",
  options: "Add between 2 and {} options.",
  optionText: "Give every option its own text.",
  optionsAlike: "“{}” and “{}” cannot be told apart in an answer. Reword one of them.",
  scale: "Set the highest value above the lowest.",
  eventContent: "Write what happens or remove this event.",
  eventWithoutRounds: "Events need at least one round. Add rounds or remove this event.",
  eventRound: "Choose a round between 1 and {}.",
};

/** What the estimate says about a setup that can run. */
export const warnings = {
  unnamedSegment: "Segment {}",
  smallSegment: "{name} gets {} {people}, which says very little. Raise its share or add people.",
  smallSegments: "{} segments get fewer than 3 people each, which says very little. Add people or use fewer segments.",
  longBackground: "The background is long. Only its first {} characters are used.",
  otherQuestion: "Your statement was written for another question. Check it, or clear it to get a new one.",
  outdated: "Your statement mentions “{}” while “{}” has changed. Change it, or clear it to get a new one.",
};

/** Why a space, a simulation or a run was not changed. */
export const refusals = {
  changed: "This simulation changed since it was read, so nothing was done. Load it again and repeat your change.",
  setupRunning: "This simulation is running. Stop it before changing its setup.",
  setupFinished: "This simulation is finished, so its setup is fixed. Duplicate it to change something.",
  alreadyRunning: "This simulation is already running.",
  finished: "This simulation is finished. Duplicate it to run it again.",
  notRunning: "This simulation is not running.",
  gone: "This {what} no longer exists. Choose another one.",
  name: "Enter a name.",
  nameTooLong: "Use at most {max} characters for the name.",
  diskFull: "The disk is full, so Current could not save. Free some space, then try again.",
  internal: "Something went wrong inside Current. Try again.",
  moreFields: "{} {} more {} attention.",
  route: "There is no route named {}",
};

/** What is wrong with an endpoint, and what to mind about it. */
export const endpoint = {
  kind: "Choose the API format.",
  url: "Enter a full URL, for example https://api.example.com/v1.",
  timeout: "Choose between 5 and 1,800 seconds.",
  keyAsName: "This looks like a key, not a name. Enter it in the API key field instead.",
  keyAsVariable: "This looks like a key, not the name of a variable. Enter it in the API key field instead.",
  keyAsModel: "This looks like a key, not a model name. Enter it in the API key field instead.",
  keyAsHeader:
    "The name of a header looks like a key. Enter the key in the API key field instead, or as the header’s value.",
  inTheOpen:
    "Something in {} looks like a key.{harmless} It is stored and shown as it is. If it is a key, enter it in the API key field instead.",
  modelInTheOpen: "a model name",
  harmless: " It may be an account id, which is fine.",
  unencrypted: "{what} sent without encryption to {host}.",
  sent: {
    both: "The key and the secret headers are",
    key: "The key is",
    headers: "The secret headers are",
    prompts: "The prompts are",
  },
  keyHeldBack:
    "The saved key belongs to {old}. Enter the key for {new}, or confirm that the saved one may be sent there.",
  headersHeldBack:
    "The saved header values belong to {old}. Enter those for {new}, or confirm that the saved ones may be sent there.",
  bothHeldBack:
    "The saved key and header values belong to {old}. Enter those for {new}, or confirm that the saved ones may be sent there.",
  /** After any of these, when others on the way can read what is sent to the new place. */
  nothingEncrypted: " Nothing sent there is encrypted.",
  /** The same host, no longer encrypted. */
  losesEncryption:
    "At {new}, the saved {what} would be sent without encryption. Keep https, or confirm that {they} may be sent this way.",
  headerValue: "Enter a value for the header {}",
};

/** What a copy is called: the first one, and those after it. */
export const copies = { first: "Copy of {original}", next: "Copy {number} of {original}" };

/** What the engine makes of an endpoint's failures. */
export const failures = {
  key: "The endpoint rejected the API key ({status}). Check the key in Settings.",
  timeout: "The endpoint did not reply within {secs} seconds. Raise the timeout in Settings or pick a faster model.",
  notListed: "This endpoint does not list its models. Check the base URL, or type the model name.",
  unreachable: "Current could not reach the endpoint. {advice}",
  reported: "The endpoint reported an error. Try again in a moment.",
  isItRunning: "Check that it is running and that the base URL is right.",
};
