import { Current } from "current-native";
import type { ApiError as ApiErrorBody, ErrorCode, FieldError, RouteName, Routes } from "./types";

/**
 * Why a request failed: a `code` to branch on, a `message` written for the person using the app, and the
 * `fields` that have a problem when `code` is `invalid`.
 */
export class ApiError extends Error implements ApiErrorBody {
  readonly code: ErrorCode;
  readonly fields: FieldError[];
  /** What the endpoint itself answered, when the failure came from one. Never part of `message`. */
  readonly remoteText: string | null;

  constructor({ code, message, fields, remoteText }: ApiErrorBody) {
    super(message);
    this.name = "ApiError";
    this.code = code;
    this.fields = fields;
    this.remoteText = remoteText;
  }
}

/** The core and the MCP server call an endpoint a provider. The window does not. */
const inWindowWords = (message: string): string =>
  message
    .replace(/\ba provider\b/g, "an endpoint")
    .replace(/\bA provider\b/g, "An endpoint")
    .replace(/\bprovider(s?)\b/g, "endpoint$1");

/** Any rejection as an [`ApiError`]. The bridge rejects with the core's error as JSON text. */
export function normalizeError(reason: unknown): ApiError {
  if (reason instanceof ApiError) return reason;
  const text = reason instanceof Error ? reason.message : String(reason);
  try {
    const parsed = JSON.parse(text) as Partial<ApiErrorBody> | null;
    if (typeof parsed?.code === "string" && typeof parsed.message === "string") {
      return new ApiError({
        code: parsed.code,
        message: inWindowWords(parsed.message),
        fields: (parsed.fields ?? []).map(({ field, message }) => ({ field, message: inWindowWords(message) })),
        remoteText: typeof parsed.remoteText === "string" ? parsed.remoteText : null,
      });
    }
  } catch {
    // Not the core's JSON: the text is the message.
  }
  return new ApiError({ code: "internal", message: text || "The request failed. Try again.", fields: [], remoteText: null });
}

/** Carries a request: a route and a JSON body in, a JSON answer out, or a rejection with the error's JSON. */
export type Transport = (route: string, body: string) => Promise<string>;

let transport: Transport = (route, body) => Current.request(route, body);

/** Puts `next` in the core's place, for tests of the interface (`tests/FakeApp.tsx`). */
export function useTransport(next: Transport): void {
  transport = next;
}

/** Asks the core. Rejects with an [`ApiError`]. */
export async function request<R extends RouteName>(
  route: R,
  ...[body]: Record<string, never> extends Routes[R]["request"] ? [body?: Routes[R]["request"]] : [body: Routes[R]["request"]]
): Promise<Routes[R]["response"]> {
  try {
    return JSON.parse(await transport(route, JSON.stringify(body ?? {}))) as Routes[R]["response"];
  } catch (reason) {
    throw normalizeError(reason);
  }
}
