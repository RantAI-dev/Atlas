import { expect, test } from "bun:test";
import { formatCount, formatMemory, formatMoment } from "./format";

test("amounts are written as a person says them", () => {
  expect([512, 1024, 1536, 4096].map(formatMemory)).toEqual([
    "512 MiB",
    "1 GiB",
    "1.5 GiB",
    "4 GiB",
  ]);
  expect([1, 2].map((count) => formatCount(count, "CPU"))).toEqual(["1 CPU", "2 CPUs"]);
});

test("a moment has the month in words and 24 hours", () => {
  expect(formatMoment(new Date(2026, 11, 27, 9, 14).toISOString())).toBe("27 December 2026, 09:14");
});
