import { expect, test } from "bun:test";
import { type ApiError, read } from "./client";

const failed = (promise: Promise<unknown>) =>
  promise.then(
    () => undefined,
    (error: unknown) => error as ApiError,
  );

test("an error keeps its code, its fields and its request id", async () => {
  const error = {
    code: "invalid_request",
    message: "Check the fields.",
    requestId: "r-1",
    errors: [{ field: "/name", code: "too_long", message: "Use 1 to 120 characters." }],
  };
  const response = new Response(null, { status: 400 });
  expect(await failed(read(Promise.resolve({ error: { error }, response })))).toMatchObject({
    code: "invalid_request",
    fields: { name: "Use 1 to 120 characters." },
    requestId: "r-1",
  });
});

test("an answer that is not from Atlas, like a proxy's page, says that Atlas is not there", async () => {
  for (const body of ["<html>Bad gateway</html>", "", undefined, null, {}]) {
    const response = new Response(null, { status: 502 });
    const error = await failed(read(Promise.resolve({ error: body, response })));
    expect(error).toMatchObject({ code: "unavailable" });
  }
});

test("no answer at all is offline", async () => {
  expect(await failed(read(Promise.reject(new TypeError("Failed to fetch"))))).toMatchObject({
    code: "offline",
  });
});
