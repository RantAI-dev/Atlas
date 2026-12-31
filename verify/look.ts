import { AxeBuilder } from "@axe-core/playwright";
import { expect, type Page, type TestInfo } from "@playwright/test";

/**
 * Keeps what the screen looks like now, in dark and in light, and fails when somebody could not read or
 * reach something on it: contrast, names, roles, order (WCAG 2.2 AA). Call it in every state the
 * feature map lists.
 */
export async function look(page: Page, info: TestInfo, state: string) {
  for (const colorScheme of ["light", "dark"] as const) {
    await page.emulateMedia({ colorScheme, reducedMotion: "reduce" });
    await page.screenshot({ path: info.outputPath(`${state}-${colorScheme}.png`) });
    const tags = ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa", "best-practice"];
    // Legacy mode checks this page only and opens no other, which would leave a recording of its own.
    const axe = new AxeBuilder({ page }).setLegacyMode().withTags(tags);
    const { violations } = await axe.analyze();
    const found = violations.flatMap(({ id, help, nodes }) =>
      nodes.map(({ html, failureSummary }) => `${id}: ${help}\n${html}\n${failureSummary}`),
    );
    expect(found, `${state}, ${colorScheme}`).toEqual([]);
  }
  const wider = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
  expect(wider, `${state}: the page scrolls sideways`).toBeLessThanOrEqual(0);
}
