import { expect, test } from "@playwright/test";
import { look } from "./look";

// The example feature, in a browser against its real service. It goes when a feature of the product
// has a flow that shows the same.
test("example: create, refuse a second one, rename, lock", async ({ page }, info) => {
  const press = (name: string) => page.getByRole("button", { name }).click();
  const heading = (name: string) => page.getByRole("heading", { name, level: 1 });

  await page.goto("/");
  await expect(page.getByText("No notes yet")).toBeVisible();
  await look(page, info, "empty");

  await page.getByRole("link", { name: "Create note" }).click();
  await press("Create note");
  await expect(page.getByLabel("Name")).toBeFocused();
  await expect(page.getByLabel("Name")).toHaveAttribute("aria-invalid", "true");
  await look(page, info, "field-error");

  await page.getByLabel("Name").fill("Atrium");
  await page.getByRole("button", { name: "Create note" }).dblclick();
  await expect(heading("Atrium")).toBeVisible();
  await look(page, info, "created");

  await page.getByRole("link", { name: "Notes" }).first().click();
  await look(page, info, "list");
  await page.getByRole("link", { name: "Create note" }).click();
  await page.getByLabel("Name").fill("Atrium");
  await press("Create note");
  await expect(page.getByRole("alert")).toContainText("The note was not created");
  await look(page, info, "refused");

  await page.getByRole("link", { name: "Cancel" }).click();
  await page.getByRole("link", { name: "Atrium" }).click();
  await press("Rename");
  await page.getByLabel("Name").fill("Lobby");
  await press("Save name");
  await expect(heading("Lobby")).toBeVisible();
  await press("Lock");
  await expect(page.getByText("Locked", { exact: true })).toBeVisible();
  await expect(page.getByRole("button", { name: "Rename" })).toHaveCount(0);

  await page.reload();
  await expect(heading("Lobby")).toBeVisible();
  await expect(page.getByText("Locked", { exact: true })).toBeVisible();
  await look(page, info, "locked");
});

test("example: on a phone the menu opens over the page and closes when something is chosen", async ({
  page,
}, info) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/notes");
  const menu = page.getByRole("navigation", { name: "Main" });
  await expect(menu).toBeHidden();
  await page.getByRole("button", { name: "Open menu" }).click();
  await expect(menu).toBeVisible();
  await look(page, info, "menu");
  await menu.getByRole("link", { name: "Notes" }).click();
  await expect(menu).toBeHidden();
  await look(page, info, "list");
});

test("example: the longest name without a space fits on every screen", async ({ page }, info) => {
  const name = "w".repeat(120);
  await page.goto("/notes/create");
  await page.getByLabel("Name").fill(name);
  await page.getByRole("button", { name: "Create note" }).click();
  await expect(page.getByRole("heading", { name })).toBeVisible();
  for (const width of [320, 768, 1280]) {
    await page.setViewportSize({ width, height: 800 });
    await look(page, info, `long-one-${width}`);
  }
  await page.getByRole("link", { name: "Notes" }).first().click();
  await expect(page.getByRole("link", { name })).toBeVisible();
  for (const width of [320, 768, 1280]) {
    await page.setViewportSize({ width, height: 800 });
    await look(page, info, `long-list-${width}`);
  }
});

test("example: what cannot be found or loaded says so", async ({ page }, info) => {
  await page.goto("/nowhere");
  await expect(page.getByText("There is nothing at this address")).toBeVisible();
  await look(page, info, "not-found");
  await page.route("**/v1/notes*", (route) => route.abort());
  await page.goto("/notes");
  await expect(page.getByText("The notes could not be loaded")).toBeVisible();
  await look(page, info, "failed");
  await page.unroute("**/v1/notes*");
  await page.getByRole("button", { name: "Try again" }).click();
  await expect(page.getByRole("link", { name: "Create note" })).toBeVisible();
});
