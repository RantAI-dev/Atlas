import { afterEach, expect, test } from "bun:test";
import { cleanup, fireEvent, render } from "@testing-library/react";
import { ApiError } from "../contracts/client";
import { Form, FormActions } from "./Form";
import { TextField } from "./TextField";

afterEach(cleanup);

const idle = { error: null, isPending: false };

function form(action: { error: ApiError | null; isPending: boolean }, sent: unknown[] = []) {
  return (
    <Form action={action} failed="Not saved" onSubmit={(values) => sent.push(values)}>
      <TextField label="Name" name="name" hint="Unique." />
      <TextField label="Memory" name="memory" />
      <FormActions submit="Save" />
    </Form>
  );
}

test("sends the text of every field by its name", () => {
  const sent: unknown[] = [];
  const { getByRole, getByLabelText } = render(form(idle, sent));
  fireEvent.change(getByLabelText("Name"), { target: { value: "web-01" } });
  fireEvent.click(getByRole("button"));
  expect(sent).toEqual([{ name: "web-01", memory: "" }]);
});

test("does not send again while it is being sent", () => {
  const sent: unknown[] = [];
  const { getByLabelText } = render(form({ ...idle, isPending: true }, sent));
  const input = getByLabelText("Name") as HTMLInputElement;
  if (input.form) fireEvent.submit(input.form);
  expect(sent).toEqual([]);
});

test("puts an error at its field and the cursor in it, and keeps what was typed", () => {
  const view = render(form(idle));
  fireEvent.change(view.getByLabelText("Memory"), { target: { value: "0" } });
  fireEvent.click(view.getByRole("button"));
  const error = new ApiError("invalid_request", "Check the fields.", { memory: "Use 1 or more." });
  view.rerender(form({ error, isPending: false }));
  const memory = view.getByLabelText("Memory") as HTMLInputElement;
  expect(memory.getAttribute("aria-invalid")).toBe("true");
  expect(document.activeElement).toBe(memory);
  expect(memory.value).toBe("0");
  expect(view.getByText("Use 1 or more.")).toBeTruthy();
  expect(view.queryByRole("alert")).toBeNull();
});

test("an error about a field the form does not have is still shown", () => {
  const view = render(form(idle));
  fireEvent.click(view.getByRole("button"));
  const error = new ApiError("invalid_request", "Check the fields.", { image: "It is gone." });
  view.rerender(form({ error, isPending: false }));
  expect(view.getByRole("alert").textContent).toContain("It is gone.");
});
