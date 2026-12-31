import { expect, test } from "bun:test";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";

/** What the script says about a console made of these files. */
async function check(files: Record<string, string>) {
  const src = await mkdtemp(join(tmpdir(), "boundaries-"));
  for (const [path, text] of Object.entries(files)) await Bun.write(join(src, path), text);
  const run = Bun.spawnSync(["bun", join(import.meta.dir, "check-boundaries.ts"), src]);
  await rm(src, { recursive: true });
  return { isOk: run.exitCode === 0, said: run.stderr.toString() };
}

const good = {
  "app/router.tsx": 'import { vms } from "../features/vms";\nexport const all = [vms];',
  "features/vms/index.tsx": 'export { VmsPage as vms } from "./VmsPage";',
  "features/vms/queries.ts":
    'import { api, read } from "../../contracts/client";\nexport const useVms = () => read(api.GET("/v1/vms"));',
  "features/vms/VmsPage.tsx":
    'import { useVms } from "./queries";\nexport function VmsPage() {\n  return <p className="text-body">{useVms()}</p>;\n}',
  "features/vms/vms.test.tsx": "",
};

test("a feature in the shape of the example passes", async () => {
  expect(await check(good)).toEqual({ isOk: true, said: "" });
});

test("ordinary code that only looks like a mistake passes", async () => {
  const text = [
    'import * as format from "./format-client";',
    'const verbs = { fetch: 1, useEffect: 2 }; const verb = "fetch"; cache.fetch("k");',
    "const a = <p className={`text-body $" + '{isOn ? "text-bad" : ""}`} />;',
    'const a = <p className={isOn ? "text-bad" : "text-ok"} />;',
    'const a = <VmTable title="state-[0]" />; const key = "disk-[0]";',
    "refetch();",
  ].join("\n");
  const router = 'import { vms } from "../features/vms/index";';
  const files = { ...good, "features/vms/Fine.tsx": text, "app/router.tsx": router };
  expect(await check(files)).toEqual({ isOk: true, said: "" });
});

test("each way around the shape is found, at its line", async () => {
  const wrong: [rule: string, line: string][] = [
    ["effect", "useEffect(run);"],
    ["effect", 'React["useLayoutEffect"](run);'],
    ["effect", 'import { useEffect as run } from "react";'],
    ["fetch", 'fetch("/v1/vms");'],
    ["fetch", "const get = globalThis.fetch;"],
    ["fetch", "new XMLHttpRequest();"],
    ["fetch", 'new EventSource("/v1/events");'],
    ["api-call", 'import { api } from "../../contracts/client";'],
    ["api-call", 'import { api as client } from "../../contracts/client";'],
    ["api-call", 'import * as client from "../../contracts/client";'],
    ["bare-element", "const a = <button>Go</button>;"],
    ["bare-element", 'const a = <a href="/nowhere">Go</a>;'],
    ["bare-element", "const a = <form onSubmit={run} />;"],
    ["bare-element", "const a = <div onClick={run} />;"],
    ["bare-element", 'const a = <svg fill="#ff0000" />;'],
    ["own-look", "const a = <p style={{ margin: 3 }} />;"],
    ["own-look", 'const a = <p className="text-[13px]" />;'],
    ["own-look", 'const a = <p className={"bg-" + color} />;'],
    ["own-look", "const a = <p className={`bg-$" + "{color}`} />;"],
    ["own-look", "const a = <p className={`text-body $" + '{isOn ? "p-[3px]" : ""}`} />;'],
    ["own-look", 'const looks = { hot: "bg-[#ff0000]" };'],
  ];
  const text = wrong.map(([, line]) => line).join("\n");
  const { said } = await check({ ...good, "features/vms/Wrong.tsx": text });
  for (const [index, [rule, line]] of wrong.entries()) {
    const reported = said
      .split("\n")
      .some((one) => one.includes(`Wrong.tsx:${index + 1} `) && one.endsWith(`[${rule}]`));
    expect(reported, `${rule}: ${line}`).toBe(true);
  }
});

test("a file in the wrong place, and a feature that nobody can reach, are found", async () => {
  const { said } = await check({
    ...good,
    "widgets/Card.tsx": "",
    "features/vms/vms.css": "p { color: red }",
    "ui/Up.tsx": 'import { vms } from "../features/vms";',
    "features/vms/Inside.tsx": 'import { x } from "../images/queries";',
    "features/vms/Example.tsx": 'import { notes } from "../../example/notes";',
    "features/images/index.tsx": "",
  });
  for (const message of [
    "src/widgets/Card.tsx: is in a folder of its own",
    "src/features/vms/vms.css: styles are only in app/app.css",
    "src/ui/Up.tsx: imports ../features/vms",
    "src/features/vms/Inside.tsx: reaches into the feature images",
    "src/features/vms/Example.tsx: imports the example",
    "src/features/images is in no menu",
    "src/features/images/queries.ts is missing",
    "src/features/images has no .test.tsx",
  ]) {
    expect(said).toContain(message);
  }
});
