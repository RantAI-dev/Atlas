import { QueryClient } from "@tanstack/react-query";
import { ApiError } from "../contracts/client";

const PASSING = ["offline", "unavailable", "timeout"];

/** Asks again only when that can help. A change is never sent twice by itself. */
export function newQueryClient(): QueryClient {
  const retry = (failures: number, error: Error) =>
    failures < 2 && error instanceof ApiError && PASSING.includes(error.code);
  return new QueryClient({ defaultOptions: { queries: { retry }, mutations: { retry: false } } });
}
