import { afterEach, expect, test } from "bun:test";
import { cleanup, render } from "@testing-library/react";
import { ApiError } from "../contracts/client";
import { ActionError } from "./ActionError";

afterEach(cleanup);

const refused = (message: string, submittedAt: number) => ({
  error: new ApiError("conflict", message),
  submittedAt,
});

test("of two refused actions, the message is of the last one", () => {
  const lock = refused("It is locked.", 1);
  const remove = refused("Only an admin can do this.", 2);
  const { getByRole } = render(<ActionError title="Refused" of={[lock, remove]} />);
  expect(getByRole("alert").textContent).toContain("Only an admin can do this.");
});

test("an old refusal goes away when the next action works", () => {
  const works = { error: null, submittedAt: 2 };
  const { queryByRole } = render(
    <ActionError title="Refused" of={[refused("It is locked.", 1), works]} />,
  );
  expect(queryByRole("alert")).toBeNull();
});
