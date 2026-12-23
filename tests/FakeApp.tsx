/** The app on `fake-core.ts`, for the tests of the interface. */
import { useTransport } from "../src/api/client";
import { fakeCore } from "./fake-core";

useTransport(fakeCore());
import("../App");
