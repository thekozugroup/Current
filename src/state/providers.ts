import { batch, signal } from "nsh";
import { type ApiError, request } from "../api/client";
import type { Provider, ProviderProbe, ProviderTestResult } from "../api/types";
import { createInOrder } from "./answers";

const list = signal<Provider[]>([]);
const state = signal<"loading" | "ready" | "failed">("loading");
const failure = signal<ApiError | null>(null);

/** The endpoints added in Settings, oldest first. */
export const providers = (): Provider[] => list();
/** Whether the endpoints have been read. */
export const providersState = (): "loading" | "ready" | "failed" => state();
/** Whether there is no endpoint yet, as far as is known. */
export const noProviders = (): boolean => state() === "ready" && list().length === 0;
/** Why reading the endpoints failed last. */
export const providersError = (): ApiError | null => failure();

const inOrder = createInOrder();

/** Reads the endpoints again. */
export const refreshProviders = (): Promise<void> =>
  inOrder(
    () => request("providers/list"),
    (next) =>
      batch(() => {
        list.set(next);
        failure.set(null);
        state.set("ready");
      }),
    (error) =>
      batch(() => {
        failure.set(error);
        if (state() === "loading") state.set("failed");
      }),
  );

/** Asks an endpoint for its models and keeps them, so that every picker offers them. */
export async function fetchModels(id: string): Promise<string[]> {
  const { models } = await request("providers/models", { id });
  await request("providers/update", { id, models });
  await refreshProviders();
  return models;
}

/** Tests an endpoint. The core keeps with a saved one whether it passed, so the list is read again. */
export async function testEndpoint(probe: ProviderProbe): Promise<ProviderTestResult> {
  const answer = await request("providers/test", probe);
  if (probe.id) await refreshProviders();
  return answer;
}

/** What the endpoint sheet is open for. */
export interface EndpointTask {
  /** The endpoint to change, or `null` to add one. */
  provider: Provider | null;
  /** Hears of the endpoint once it is saved. */
  onSaved?: (provider: Provider) => void;
}

const task = signal<EndpointTask | null>(null);
export const endpointTask = (): EndpointTask | null => task();

/** Opens the sheet that adds an endpoint, over any page. */
export const addEndpoint = (onSaved?: (provider: Provider) => void): void => task.set({ provider: null, onSaved });
/** Opens the sheet that changes an endpoint, over any page. */
export const editEndpoint = (provider: Provider, onSaved?: (provider: Provider) => void): void =>
  task.set({ provider, onSaved });
export const closeEndpointSheet = (): void => task.set(null);
