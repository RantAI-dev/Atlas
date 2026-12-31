import { expect, test } from "bun:test";
import { failure, ok, openPage, page } from "../../testing/render";
import { notes } from ".";

const id = "0193b2c4-7a1e-7c3f-9d2a-5e8f1b6c4d90";
const atrium = {
  id,
  name: "Atrium",
  isLocked: false,
  createdAt: "2026-11-11T08:30:00.000Z",
  updatedAt: "2026-11-11T08:30:00.000Z",
};
const ONE = `/v1/notes/${id}`;

test("lists the notes, page by page", async () => {
  const lobby = { ...atrium, id: "0193b2c4-0000-7c3f-9d2a-5e8f1b6c4d90", name: "Lobby" };
  const screen = openPage(notes, "/notes", { "GET /v1/notes": page([atrium], "next") });
  expect(await screen.findByRole("link", { name: "Atrium" })).toBeTruthy();
  screen.answer("GET /v1/notes", page([lobby]));
  await screen.press("Show more");
  expect(screen.getByRole("link", { name: "Lobby" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Show more" })).toBeNull();
});

test("tries the next page again when it failed", async () => {
  const lobby = { ...atrium, id: "0193b2c4-0000-7c3f-9d2a-5e8f1b6c4d90", name: "Lobby" };
  const screen = openPage(notes, "/notes", { "GET /v1/notes": page([atrium], "next") });
  await screen.findByRole("link", { name: "Atrium" });
  screen.answer("GET /v1/notes", failure("unavailable"));
  await screen.press("Show more");
  expect(screen.getByText("The rest could not be loaded")).toBeTruthy();
  screen.answer("GET /v1/notes", page([lobby]));
  await screen.press("Try again");
  expect(screen.getByRole("link", { name: "Atrium" })).toBeTruthy();
  expect(screen.getByRole("link", { name: "Lobby" })).toBeTruthy();
});

test("says how to start when there are none", async () => {
  const screen = openPage(notes, "/notes", { "GET /v1/notes": page([]) });
  expect(await screen.findByText("No notes yet")).toBeTruthy();
  expect(screen.getAllByRole("link", { name: "Create note" })).toHaveLength(1);
});

test("a list that fails says so, and can be tried again", async () => {
  const screen = openPage(notes, "/notes", { "GET /v1/notes": failure("unavailable") });
  expect(await screen.findByText("The notes could not be loaded")).toBeTruthy();
  expect(screen.getByText("test-request")).toBeTruthy();
  screen.answer("GET /v1/notes", page([atrium]));
  await screen.press("Try again");
  expect(screen.getByRole("link", { name: "Atrium" })).toBeTruthy();
});

test("creates a note and opens it", async () => {
  const screen = openPage(notes, "/notes/create", {
    "POST /v1/notes": { status: 201, body: atrium },
    [`GET ${ONE}`]: ok(atrium),
  });
  await screen.fill("Name", "Atrium");
  await screen.press("Create note");
  expect(await screen.findByRole("heading", { name: "Atrium" })).toBeTruthy();
  expect(screen.sent("POST /v1/notes")).toEqual([{ name: "Atrium" }]);
  expect(screen.address()).toBe(`/notes/${id}`);
});

test("shows what is wrong at the field, and a refusal above the form", async () => {
  const screen = openPage(notes, "/notes/create", {
    "POST /v1/notes": failure("invalid_request", { name: "Use 1 to 120 characters." }),
  });
  await screen.press("Create note");
  expect(await screen.findByText("Use 1 to 120 characters.")).toBeTruthy();
  expect(screen.queryByRole("alert")).toBeNull();

  screen.answer("POST /v1/notes", failure("conflict"));
  await screen.press("Create note");
  expect((await screen.findByRole("alert")).textContent).toContain("The note was not created");
});

test("renames a note", async () => {
  const lobby = { ...atrium, name: "Lobby" };
  const answers = { [`GET ${ONE}`]: ok(atrium), [`PATCH ${ONE}`]: ok(lobby) };
  const screen = openPage(notes, `/notes/${id}`, answers);
  await screen.press("Rename");
  await screen.fill("Name", "Lobby");
  screen.answer(`GET ${ONE}`, ok(lobby));
  await screen.press("Save name");
  expect(await screen.findByRole("heading", { name: "Lobby" })).toBeTruthy();
  expect(screen.sent(`PATCH ${ONE}`)).toEqual([{ name: "Lobby" }]);
});

test("a locked note cannot be changed, and a refused lock says why", async () => {
  const answers = { [`GET ${ONE}`]: ok(atrium), [`POST ${ONE}/lock`]: failure("forbidden") };
  const screen = openPage(notes, `/notes/${id}`, answers);
  await screen.press("Lock");
  expect((await screen.findByRole("alert")).textContent).toContain("The note was not locked");

  const locked = ok({ ...atrium, isLocked: true });
  screen.answer(`POST ${ONE}/lock`, locked);
  screen.answer(`GET ${ONE}`, locked);
  await screen.press("Lock");
  expect(await screen.findByText("Locked")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Rename" })).toBeNull();
});
