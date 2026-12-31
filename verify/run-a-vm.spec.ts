import { execFileSync } from "node:child_process";
import { dirname, resolve } from "node:path";
import { expect, type Page, type TestInfo, test } from "@playwright/test";
import { look } from "./look";

// run-a-vm E1, in a browser against a whole server with a real VM. Accounts are made on the server
// the way an administrator would, and the accounts and passwords here are made up for this run.
const root = resolve(dirname(__filename), "..");
const developer = { name: "tester1", password: "a-correct-test-password-1" };
const viewer = { name: "looker1", password: "a-viewer-password-12" };
const vmUser = "vmtester";
const vmPassword = "a-test-vm-password-1";

type Flow = { vmId: string; vmUrl: string };
type Account = { name: string; password: string };

function onServer(args: string[], input?: string): string {
  return execFileSync("bash", ["scripts/dev-server.sh", ...args], {
    cwd: root,
    encoding: "utf8",
    input,
  });
}

function makeAccount(role: string, account: Account) {
  onServer(["atlasd", "account", role, account.name], `${account.password}\n`);
}

// The server names a VM's unit after its id written in base 32 (see crates/agent short_id).
function shortId(id: string): string {
  const number = BigInt(`0x${id.replaceAll("-", "")}`);
  let short = "";
  for (let place = 25; place >= 0; place -= 1) {
    const digit = Number((number >> BigInt(5 * place)) & 31n);
    short += digit < 10 ? String(digit) : String.fromCharCode(97 + digit - 10);
  }
  return short;
}

async function signInAs(page: Page, account: Account) {
  await page.getByLabel("Account", { exact: true }).fill(account.name);
  await page.getByLabel("Password", { exact: true }).fill(account.password);
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page.getByLabel("Account", { exact: true })).toBeHidden();
}

async function signOut(page: Page) {
  await page.getByRole("button", { name: "Sign out" }).click();
  await expect(page.getByLabel("Account", { exact: true })).toBeVisible();
}

async function signInWrong(page: Page, info: TestInfo) {
  await page.goto("/");
  await expect(page.getByLabel("Account", { exact: true })).toBeVisible();
  await look(page, info, "sign-in");

  await page.getByLabel("Account", { exact: true }).fill(developer.name);
  await page.getByLabel("Password", { exact: true }).fill("a-wrong-password-1");
  await page.getByRole("button", { name: "Sign in" }).click();
  await expect(page.getByText("The account or the password is not right.")).toBeVisible();
  await expect(page.getByLabel("Account", { exact: true })).toHaveValue(developer.name);
  await look(page, info, "sign-in-wrong");
}

async function emptyListAndCreate(page: Page, info: TestInfo) {
  await signInAs(page, developer);
  await expect(page.getByRole("heading", { name: "Virtual machines", level: 1 })).toBeVisible();
  await expect(page.getByText("No virtual machines yet")).toBeVisible();
  await look(page, info, "list-empty");

  await page.getByRole("link", { name: "Create VM" }).click();
  await expect(page.getByRole("heading", { name: "Create a VM", level: 1 })).toBeVisible();
  await expect(page.getByRole("radio", { name: /Debian 13/ })).toBeChecked();
  await look(page, info, "create-empty");
}

async function wrongFields(page: Page, info: TestInfo) {
  await page.getByLabel("Name", { exact: true }).fill("Web 01");
  await page.getByLabel("CPUs", { exact: true }).fill("0");
  await page.getByLabel("Memory", { exact: true }).fill("0.2");
  await page.getByLabel("Disk", { exact: true }).fill("2");
  await page.getByLabel("User name", { exact: true }).fill("root");
  await page.getByLabel("Password", { exact: true }).fill("kopi123");
  await page.getByRole("button", { name: "Create VM" }).click();
  await expect(page.getByRole("heading", { name: "Create a VM", level: 1 })).toBeVisible();
  await expect(page.getByText("Use only small letters, digits and hyphens: web-01")).toBeVisible();
  await expect(page.getByText("Use a value from 1 to 256.")).toBeVisible();
  await expect(page.getByText("Use 512 MiB to 16 TiB.")).toBeVisible();
  await expect(page.getByText("Debian 13 needs 3 GiB.")).toBeVisible();
  await expect(page.getByText("Linux already has this account.")).toBeVisible();
  await expect(page.getByText("7 characters. At least 8.")).toBeVisible();
  await page.evaluate(() => window.scrollTo(0, 0));
  await look(page, info, "create-wrong");
}

async function fillVm(page: Page, name: string) {
  await page.getByLabel("Name", { exact: true }).fill(name);
  await page.getByLabel("CPUs", { exact: true }).fill("2");
  await page.getByLabel("Memory", { exact: true }).fill("4");
  await page.getByLabel("Disk", { exact: true }).fill("20");
  await page.getByLabel("User name", { exact: true }).fill(vmUser);
  await page.getByLabel("Password", { exact: true }).fill(vmPassword);
}

async function createWeb01(page: Page, info: TestInfo) {
  await fillVm(page, "web-01");
  await expect(page.getByRole("radio", { name: /Debian 13/ })).toBeChecked();

  const asked = Date.now();
  await page.getByRole("button", { name: "Create VM" }).click();
  await expect(page.getByRole("link", { name: "web-01" })).toBeVisible();
  await expect(page.getByText("Creating", { exact: true })).toBeVisible();
  await look(page, info, "list-creating");
  await expect(page.getByText("Running", { exact: true }).first()).toBeVisible({
    timeout: 15_000,
  });
  const took = Date.now() - asked;
  expect(took, `Create to Running took ${took}ms`).toBeLessThanOrEqual(15_000);
  await look(page, info, "list-running");
}

async function nameTaken(page: Page, info: TestInfo) {
  await page.getByRole("link", { name: "Create VM" }).click();
  await expect(page.getByRole("heading", { name: "Create a VM", level: 1 })).toBeVisible();
  await fillVm(page, "web-01");
  await page.getByRole("button", { name: "Create VM" }).click();
  await expect(page.getByRole("alert")).toContainText("The VM was not created");
  await expect(page.getByRole("alert")).toContainText(
    "Another one has this name or value already.",
  );
  await expect(page.getByLabel("Name", { exact: true })).toHaveValue("web-01");
  await expect(page.getByRole("heading", { name: "Create a VM", level: 1 })).toBeVisible();
  await page.evaluate(() => window.scrollTo(0, 0));
  await look(page, info, "create-name-taken");
}

async function vmPageRunning(page: Page, info: TestInfo, flow: Flow) {
  await page.getByRole("link", { name: "Cancel" }).click();
  await page.getByRole("link", { name: "web-01" }).click();
  await expect(page.getByRole("heading", { name: "web-01", level: 1 })).toBeVisible();
  await expect(page.getByText("Running", { exact: true })).toBeVisible();
  await expect(page.getByText("2 CPUs, 4 GiB memory")).toBeVisible();
  await expect(page.getByText("20 GiB")).toBeVisible();
  await expect(page.getByText("Debian 13")).toBeVisible();
  await expect(page.getByText(vmUser)).toBeVisible();
  await expect(page.getByText(`${developer.name},`, { exact: false })).toBeVisible();
  flow.vmUrl = page.url();
  flow.vmId = flow.vmUrl.split("/vms/")[1] ?? "";
  expect(flow.vmId, `the address names the VM: ${flow.vmUrl}`).toMatch(/^[0-9a-f-]+$/);
  await look(page, info, "vm-running");

  await page.reload();
  await expect(page.getByRole("heading", { name: "web-01", level: 1 })).toBeVisible();
  await expect(page.getByText("Running", { exact: true })).toBeVisible();
}

async function offWithin2Seconds(page: Page, info: TestInfo, flow: Flow) {
  onServer(["run", "systemctl", "stop", `atlas-vm@${shortId(flow.vmId)}.service`]);
  const changed = Date.now();
  await expect(page.getByText("Off", { exact: true })).toBeVisible({ timeout: 10_000 });
  const took = Date.now() - changed;
  expect(took, `server Off to screen Off took ${took}ms`).toBeLessThanOrEqual(2_000);
  await look(page, info, "vm-off");
}

async function viewerCannotCreate(page: Page) {
  await signOut(page);
  await signInAs(page, viewer);
  await page.goto("/vms");
  await expect(page.getByRole("link", { name: "web-01" })).toBeVisible();

  await page.getByRole("link", { name: "Create VM" }).click();
  await fillVm(page, "web-09");
  await page.getByRole("button", { name: "Create VM" }).click();
  await expect(page.getByRole("alert")).toContainText("The VM was not created");
  await expect(page.getByRole("alert")).toContainText("You do not have permission to do this.");

  await page.getByRole("link", { name: "Cancel" }).click();
  await expect(page.getByText("web-09")).toHaveCount(0);

  await signOut(page);
  await signInAs(page, developer);
  await expect(page.getByRole("link", { name: "web-01" })).toBeVisible();
}

async function unknown(page: Page, info: TestInfo, flow: Flow) {
  await page.goto(flow.vmUrl);
  await expect(page.getByRole("heading", { name: "web-01", level: 1 })).toBeVisible();
  try {
    onServer(["run", "systemctl", "stop", "atlas-agent.service"]);
    await expect(page.getByText("Unknown", { exact: true })).toBeVisible({ timeout: 90_000 });
    await look(page, info, "vm-unknown");

    await page.goto("/vms");
    await expect(page.getByText("The state of the VMs is not known right now")).toBeVisible();
    await expect(page.getByText("Unknown", { exact: true })).toBeVisible();
    await look(page, info, "list-unknown");
  } finally {
    onServer(["run", "systemctl", "start", "atlas-agent.service"]);
  }
}

test.beforeAll(() => {
  makeAccount("developer", developer);
  makeAccount("viewer", viewer);
});

test("run-a-vm E1: a developer creates web-01 from Debian 13 and it goes from Creating to Running", async ({
  page,
}, info) => {
  // Unknown takes more than 30 seconds to show; the other states take a while too.
  test.setTimeout(300_000);
  const flow: Flow = { vmId: "", vmUrl: "" };

  await test.step("run-a-vm E1: sign in, empty and with a wrong password", async () => {
    await signInWrong(page, info);
  });
  await test.step("run-a-vm E1: the empty list and the empty create page", async () => {
    await emptyListAndCreate(page, info);
  });
  await test.step("run-a-vm E1: every wrong field is named at once", async () => {
    await wrongFields(page, info);
  });
  await test.step("run-a-vm E1: Creating, then Running without a reload, within 15 seconds", async () => {
    await createWeb01(page, info);
  });
  await test.step("run-a-vm E1: the name web-01 is taken, and what was typed stays", async () => {
    await nameTaken(page, info);
  });
  await test.step("run-a-vm E1: the page of web-01 shows Running, also after a reload", async () => {
    await vmPageRunning(page, info, flow);
  });
  await test.step("run-a-vm E1: Off on the screen within 2 seconds of the unit ending", async () => {
    await offWithin2Seconds(page, info, flow);
  });
  await test.step("run-a-vm E1: a viewer cannot create a VM, and nothing is made", async () => {
    await viewerCannotCreate(page);
  });
  await test.step("run-a-vm E1: stopping the agent shows Unknown", async () => {
    await unknown(page, info, flow);
  });
  await test.step("run-a-vm E1: signing out returns to sign-in", async () => {
    await signOut(page);
    await expect(page.getByRole("button", { name: "Sign in" })).toBeVisible();
  });
});
