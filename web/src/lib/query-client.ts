import { QueryCache, QueryClient } from "@tanstack/react-query";
import { ApiError } from "../contracts/client";

const PASSING = ["offline", "unavailable", "timeout"];

/** The key of who is signed in. */
export const SESSION = "session";

/** Asks again only when that can help. A change is never sent twice by itself. */
export function newQueryClient(): QueryClient {
  const retry = (failures: number, error: Error) =>
    failures < 2 && error instanceof ApiError && PASSING.includes(error.code);
  // When a session has ended, the first load that finds out makes the console ask who is signed in.
  const onError = (error: Error, { queryKey }: { queryKey: readonly unknown[] }) => {
    if (error instanceof ApiError && error.code === "unauthenticated" && queryKey[0] !== SESSION)
      void client.invalidateQueries({ queryKey: [SESSION] });
  };
  const client = new QueryClient({
    queryCache: new QueryCache({ onError }),
    defaultOptions: { queries: { retry }, mutations: { retry: false } },
  });
  return client;
}
