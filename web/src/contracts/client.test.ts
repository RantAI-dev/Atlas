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
  for (const body of [
    "<html>",
    "",
    undefined,
    null,
    {},
    { error: {} },
    { error: "x" },
    { error: { code: 1 } },
  ]) {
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

test("two errors of one field are both kept, and odd ones do no harm", async () => {
  const response = new Response(null, { status: 400 });
  const send = (errors: unknown) =>
    failed(
      read(Promise.resolve({ error: { error: { code: "a", message: "b", errors } }, response })),
    );
  const two = [
    { field: "/name", message: "Too long." },
    { field: "/name", message: "No spaces." },
  ];
  expect(await send(two)).toMatchObject({ fields: { name: "Too long. No spaces." } });
  for (const odd of ["oops", null, 3])
    expect(await send(odd)).toMatchObject({ code: "a", fields: {} });
  expect(await send([{ field: "/constructor", message: "No." }])).toMatchObject({
    fields: { constructor: "No." },
  });
  expect(await send([{ message: "No field." }, "x"])).toMatchObject({ code: "a" });
});
