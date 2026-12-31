import createClient from "openapi-fetch";
import type { components, paths } from "./api.gen";

/** A type of the API by its name in the Rust code: `Schema<"VmView">`. */
export type Schema<Name extends keyof components["schemas"]> = components["schemas"][Name];

export function createApi<Paths extends object>() {
  return createClient<Paths>({ baseUrl: location.origin, fetch: (request) => fetch(request) });
}

/** The typed API. Call it only in a feature's `queries.ts`, always inside `read()`. */
export const api = createApi<paths>();

/** Why a request failed. `code` is a row of `.agents/error-codes.tsv`, or `offline`. */
export class ApiError extends Error {
  constructor(
    readonly code: string,
    message: string,
    /** Message by field name, for a form: `{ name: "Use 1 to 120 characters." }`. */
    readonly fields: Record<string, string> = {},
    /** Finds this request in the log of the server. */
    readonly requestId?: string,
  ) {
    super(message);
  }
}

type Result<Data> = { data?: Data; error?: unknown; response: Response };

/** The body of a good response. Anything else is thrown as an `ApiError`, which React Query keeps. */
export async function read<Data>(request: Promise<Result<Data>>): Promise<Data> {
  const result = await request.catch(() => {
    throw new ApiError("offline", "Atlas did not answer. Check your connection and try again.");
  });
  if (result.response.ok) return result.data as Data;
  throw toApiError(result.error);
}

/** Any body at all may arrive here: a proxy in between can answer in place of Atlas. */
function toApiError(body: unknown): ApiError {
  const { code, message, requestId, errors } = partsOf(partsOf(body).error);
  if (typeof code !== "string" || typeof message !== "string") {
    return new ApiError("unavailable", "Atlas is not available right now. Try again in a moment.");
  }
  const fields = new Map<string, string>();
  for (const one of Array.isArray(errors) ? errors.map(partsOf) : []) {
    const name = String(one.field ?? "").replace(/^\//, "");
    fields.set(name, [fields.get(name), one.message].filter(Boolean).join(" "));
  }
  return new ApiError(
    code,
    message,
    Object.fromEntries(fields),
    typeof requestId === "string" ? requestId : undefined,
  );
}

function partsOf(value: unknown): Record<string, unknown> {
  return typeof value === "object" && value !== null ? { ...value } : {};
}
