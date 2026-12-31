import { createApi } from "../contracts/client";
import type { components, paths } from "./api.gen";

/** The API of the example service. A feature takes `api` and `Schema` from `contracts/client`. */
export const api = createApi<paths>();

export type Schema<Name extends keyof components["schemas"]> = components["schemas"][Name];
