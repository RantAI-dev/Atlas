import { afterEach, expect, test } from "bun:test";
import { QueryClient, QueryClientProvider, useMutation } from "@tanstack/react-query";
import { cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { ApiError } from "../contracts/client";
import { ActionButton } from "./ActionButton";
import { Form, FormActions } from "./Form";
import { TextField } from "./TextField";

afterEach(cleanup);

type Vm = { name: string; cpus: number };

type Server = { save: (vm: Vm) => Promise<string>; onDone: () => void };

function VmForm({ save, onDone }: Server) {
  const action = useMutation<string, ApiError, Vm>({ mutationFn: save });
  return (
    <Form
      action={action}
      failed="Not saved"
      input={(text) => ({ name: text("name"), cpus: Number(text("cpus")) })}
      onDone={onDone}
    >
      <TextField label="Name" name="name" hint="Unique." />
      <TextField label="CPUs" name="cpus" defaultValue="2" />
      <FormActions submit="Save" />
    </Form>
  );
}

function StartButtons({ start }: { start: () => Promise<void> }) {
  const action = useMutation<void, ApiError>({ mutationFn: start });
  return (
    <>
      <ActionButton action={action}>Start</ActionButton>
      <ActionButton action={action}>Start again</ActionButton>
    </>
  );
}

const show = (part: ReactNode) =>
  render(<QueryClientProvider client={new QueryClient()}>{part}</QueryClientProvider>);

/** A form whose server gives these answers in turn, and what was sent to it. */
function openForm(...answers: (ApiError | "ok")[]) {
  const sent: Vm[] = [];
  let done = 0;
  const save = async (vm: Vm) => {
    sent.push(vm);
    const answer = answers.shift();
    if (answer instanceof ApiError) throw answer;
    return "saved";
  };
  const onDone = () => {
    done += 1;
  };
  const view = show(<VmForm save={save} onDone={onDone} />);
  const field = (label: string) => view.getByLabelText(label) as HTMLInputElement;
  return {
    ...view,
    sent,
    done: () => done,
    field,
    type: (label: string, value: string) => fireEvent.change(field(label), { target: { value } }),
    save: () => fireEvent.click(view.getByRole("button")),
  };
}

const wrong = (fields: Record<string, string>) =>
  new ApiError("invalid_request", "Check the fields.", fields);

test("a double click sends once, and the next click sends again", async () => {
  const form = openForm("ok", "ok");
  form.type("Name", "web-01");
  form.save();
  form.save();
  await waitFor(() => expect(form.done()).toBe(1));
  expect(form.sent).toEqual([{ name: "web-01", cpus: 2 }]);
  await waitFor(() => expect(form.getByRole("button").hasAttribute("disabled")).toBe(false));
  form.save();
  await waitFor(() => expect(form.sent).toHaveLength(2));
});

test("puts an error at its field and the cursor in it, until the reader corrects it", async () => {
  const form = openForm(wrong({ cpus: "Use 1 or more." }));
  form.type("CPUs", "0");
  form.save();
  expect(await form.findByText("Use 1 or more.")).toBeTruthy();
  expect(document.activeElement).toBe(form.field("CPUs"));
  expect(form.field("CPUs").getAttribute("aria-invalid")).toBe("true");
  expect(form.field("CPUs").value).toBe("0");
  expect(form.queryByRole("alert")).toBeNull();
  expect(form.done()).toBe(0);

  form.type("CPUs", "4");
  expect(form.queryByText("Use 1 or more.")).toBeNull();
  expect(form.field("CPUs").getAttribute("aria-invalid")).toBe("false");
});

test("the same error twice is shown twice", async () => {
  const form = openForm(wrong({ name: "Taken." }), wrong({ name: "Taken." }));
  form.save();
  expect(await form.findByText("Taken.")).toBeTruthy();
  form.type("Name", "again");
  form.save();
  expect(await form.findByText("Taken.")).toBeTruthy();
});

test("an error about a field the form does not have is still shown", async () => {
  const form = openForm(wrong({ image: "It is gone.", name: "Taken." }));
  form.save();
  const alert = await form.findByRole("alert");
  expect(alert.textContent).toContain("It is gone.");
  expect(alert.textContent).not.toContain("Taken.");
});

test("two clicks at once send once, also on two buttons of the same action", async () => {
  let sent = 0;
  const start = async () => {
    sent += 1;
  };
  const view = show(<StartButtons start={start} />);
  const click = (name: string) => fireEvent.click(view.getByRole("button", { name }));
  click("Start");
  click("Start");
  click("Start again");
  await waitFor(() => expect(sent).toBe(1));
  await waitFor(() => {
    for (const button of view.getAllByRole("button")) {
      expect(button.hasAttribute("disabled")).toBe(false);
    }
  });
  expect(sent).toBe(1);
  click("Start again");
  await waitFor(() => expect(sent).toBe(2));
});
