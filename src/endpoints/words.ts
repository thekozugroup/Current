/** What more than one page says and knows of an endpoint. */
import type { Provider, ProviderStep } from "../api/types";
import { counted } from "../ui";

/** What an endpoint is, with examples, for the settings. */
export const WHAT_AN_ENDPOINT_IS =
  "An endpoint connects Current to the AI that plays the people: a service such as OpenAI, or a server on this computer such as Ollama.";
/** The same in one line, wherever there is no endpoint yet. */
export const ENDPOINT_IN_SHORT = "An endpoint connects Current to the AI that plays the people.";

/** What the list of models says while it is empty. */
export const NO_KNOWN_MODELS = "No known models. Fetch them or type a name.";

const GAPS: Record<ProviderStep, string> = { test: "Not tested yet", model: "No default model" };

/** Whether only a test with a model is sure to check the key, as some endpoints list their models to anyone. */
const needsModelToTest = ({ missing, keySource }: Pick<Provider, "missing" | "keySource">): boolean =>
  keySource !== "none" && !!missing?.includes("test") && missing.includes("model");

/**
 * What is still to do before an endpoint is sure to work, in the words of the list. It can be saved without. While a
 * test's result is `shown`, that says more than that the endpoint is not tested.
 */
export const gapsOf = (provider: Pick<Provider, "missing" | "keySource">, shown = false): string[] =>
  needsModelToTest(provider)
    ? ["Choose a model to test the key"]
    : (provider.missing ?? []).filter((step) => !(shown && step === "test")).map((step) => GAPS[step]);

/** What the setup says, beside a Test button, of an endpoint that is not tested, or `undefined` for one that is. */
export const untestedHint = ({ missing }: Pick<Provider, "missing">): string | undefined =>
  missing?.includes("test") ? `${GAPS.test}.` : undefined;

/** What to go by where a model is to be chosen. A list of bare names, the newest first, does not say. */
export const WHICH_MODEL = "A small, fast one is usually enough and costs less.";

/** How many models an endpoint has. `next` is what to do with them while none is `chosen`. */
export const foundText = (count: number, chosen: boolean, next = "Choose one."): string =>
  count === 0
    ? "The endpoint lists no models. Type a name."
    : `${counted(count, "model", "models")} found.${chosen ? "" : ` ${next}`}`;

/** The part of a base URL that says who answers: the host, and the port where it has one. */
export const hostOf = (baseUrl: string): string => /^[a-z]+:\/\/([^/]+)/i.exec(baseUrl)?.[1] ?? baseUrl;

/** Whether the endpoint runs on this computer, so that nobody charges for its answers. */
export const isLocal = (baseUrl: string): boolean =>
  /^(localhost|127(\.\d{1,3}){3}|\[::1\])$/i.test(hostOf(baseUrl).replace(/:\d+$/, ""));
