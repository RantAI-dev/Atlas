import { expect, test } from "bun:test";
import { ApiError } from "../contracts/client";
import { newQueryClient } from "./query-client";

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
