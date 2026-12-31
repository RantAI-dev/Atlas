import { expect, test } from "bun:test";
import { ApiError } from "../contracts/client";
import { newQueryClient, SESSION } from "./query-client";

/** How often a load is tried when it always ends with this code. */
async function tries(code: string) {
  let count = 0;
  const queryFn = () => {
    count += 1;
    return Promise.reject(new ApiError(code, "No."));
  };
  const client = newQueryClient();
  await client.query({ queryKey: [code], queryFn, retryDelay: 0 }).catch(() => undefined);
  return count;
}

test("a load is tried again only when that can help", async () => {
  expect(await tries("unavailable")).toBe(3);
  expect(await tries("not_found")).toBe(1);
});

test("a load that finds the session ended makes the console ask who is signed in", async () => {
  const client = newQueryClient();
  client.setQueryData([SESSION], { name: "Raka" });
  const isAsked = () => client.getQueryState([SESSION])?.isInvalidated;
  const load = (key: string, code: string) => {
    const queryFn = () => Promise.reject(new ApiError(code, "No."));
    return client.query({ queryKey: [key], queryFn }).catch(() => undefined);
  };
  await load("vms", "not_found");
  expect(isAsked()).toBe(false);
  await load("vms", "unauthenticated");
  expect(isAsked()).toBe(true);
});
