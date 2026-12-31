import { expect, test } from "bun:test";
import { createRoute } from "@tanstack/react-router";
import { root } from "../../lib/root";
import { failure, ok, openPage } from "../../testing/render";
import { SignedIn, User } from ".";

const raka = { name: "Raka", role: "developer" };
const inside = createRoute({
  getParentRoute: () => root,
  path: "/inside",
  component: () => (
    <SignedIn>
      <p>Inside</p>
      <User />
    </SignedIn>
  ),
});
const open = (session: ReturnType<typeof ok>) =>
  openPage({ routes: [inside] }, "/inside", { "GET /v1/session": session });

test("somebody who is not signed in signs in, and is where they wanted to be", async () => {
  const screen = open(failure("unauthenticated"));
  await screen.fill("Account", "raka");
  await screen.fill("Password", "a long password");
  expect(screen.queryByText("Inside")).toBeNull();
  screen.answer("POST /v1/session", { status: 201, body: raka });
  await screen.press("Sign in");
  expect(await screen.findByText("Inside")).toBeTruthy();
  expect(screen.getByText("Developer")).toBeTruthy();
  expect(screen.address()).toBe("/inside");
  expect(screen.sent("POST /v1/session")).toEqual([{ name: "raka", password: "a long password" }]);
});

test("a wrong password is refused, and what was typed stays", async () => {
  const screen = open(failure("unauthenticated"));
  await screen.fill("Account", "raka");
  screen.answer("POST /v1/session", failure("unauthenticated"));
  await screen.press("Sign in");
  expect((await screen.findByRole("alert")).textContent).toBe("Failed: unauthenticated.");
  expect(screen.getByDisplayValue("raka")).toBeTruthy();
});

test("signing out leads back to signing in", async () => {
  const screen = open(ok(raka));
  await screen.findByText("Inside");
  screen.answer("DELETE /v1/session", ok(null));
  screen.answer("GET /v1/session", failure("unauthenticated"));
  await screen.press("Sign out");
  expect(await screen.findByLabelText("Password")).toBeTruthy();
  expect(screen.queryByText("Inside")).toBeNull();
});

test("when Atlas does not answer, nobody is asked for a password", async () => {
  const screen = open(failure("unavailable"));
  expect(await screen.findByText("Atlas could not be opened")).toBeTruthy();
  expect(screen.queryByLabelText("Password")).toBeNull();
  screen.answer("GET /v1/session", ok(raka));
  await screen.press("Try again");
  expect(await screen.findByText("Inside")).toBeTruthy();
});
