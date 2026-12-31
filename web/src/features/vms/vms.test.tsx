import { expect, test } from "bun:test";
import { failure, ok, openPage, page } from "../../testing/render";
import { vms } from ".";

const id = "0193b2c4-7a1e-7c3f-9d2a-5e8f1b6c4d90";
const vm = {
  id,
  name: "web-01",
  state: "creating",
  imageName: "Debian 13",
  cpus: 1,
  memoryMib: 512,
  diskGib: 20,
  userName: "raka",
  createdBy: "Raka",
  createdAt: "2026-12-27T08:30:00.000Z",
};
const debian = { id: "debian", name: "Debian 13", diskGib: 3, createdAt: vm.createdAt };
const ubuntu = { ...debian, id: "ubuntu", name: "Ubuntu 26.04 LTS", diskGib: 4 };

test("a VM in the list goes to Running without anybody doing something", async () => {
  const screen = openPage(vms, "/vms", { "GET /v1/vms": page([vm]) });
  expect(await screen.findByText("Creating")).toBeTruthy();
  expect(screen.getByText("1 CPU, 512 MiB")).toBeTruthy();
  screen.answer("GET /v1/vms", page([{ ...vm, state: "running" }]));
  expect(await screen.findByText("Running", {}, { timeout: 2000 })).toBeTruthy();
});

test("the first VM is asked for in one place", async () => {
  const screen = openPage(vms, "/vms", { "GET /v1/vms": page([]) });
  expect(await screen.findByText("No virtual machines yet")).toBeTruthy();
  expect(screen.getAllByRole("link", { name: "Create VM" })).toHaveLength(1);
});

test("a state that is not known is said, and never shown as Off", async () => {
  const unknown = { ...vm, state: "unknown" };
  const list = openPage(vms, "/vms", { "GET /v1/vms": page([unknown]) });
  expect(await list.findByText("The state of the VMs is not known right now")).toBeTruthy();
  const one = openPage(vms, `/vms/${id}`, { [`GET /v1/vms/${id}`]: ok(unknown) });
  expect(await one.findByText("Unknown")).toBeTruthy();
  expect(one.getByText("If the VM was on", { exact: false })).toBeTruthy();
});

test("creates a VM from the chosen image, with memory in MiB", async () => {
  const screen = openPage(vms, "/vms/create", {
    "GET /v1/images": page([debian, ubuntu]),
    "POST /v1/vms": { status: 201, body: vm },
    "GET /v1/vms": page([vm]),
  });
  await screen.fill("Name", "web-01");
  expect(screen.getByRole("radio", { name: /Debian/, checked: true })).toBeTruthy();
  screen.getByRole("radio", { name: /Ubuntu/ }).click();
  await screen.fill("Memory", "0.5");
  await screen.fill("User name", "raka");
  await screen.fill("Password", "a password 1");
  await screen.press("Create VM");
  expect(await screen.findByRole("link", { name: "web-01" })).toBeTruthy();
  expect(screen.address()).toBe("/vms");
  expect(screen.sent("POST /v1/vms")).toEqual([
    {
      name: "web-01",
      imageId: "ubuntu",
      cpus: 2,
      memoryMib: 512,
      diskGib: 20,
      userName: "raka",
      password: "a password 1",
    },
  ]);
});

test("what the server refuses stands at its field, also at the choice of an image", async () => {
  const screen = openPage(vms, "/vms/create", {
    "GET /v1/images": page([debian]),
    "POST /v1/vms": failure("invalid_request", {
      imageId: "Choose an image from the list.",
      memoryMib: "Use 512 MiB to 16 TiB.",
    }),
  });
  await screen.press("Create VM");
  expect(await screen.findByText("Use 512 MiB to 16 TiB.")).toBeTruthy();
  expect(screen.getByText("Choose an image from the list.")).toBeTruthy();
  expect(screen.queryByRole("alert")).toBeNull();
});

test("without an image there is no form, but the way to get one", async () => {
  const screen = openPage(vms, "/vms/create", { "GET /v1/images": page([]) });
  expect(await screen.findByText("There is nothing to start from")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Create VM" })).toBeNull();
});
