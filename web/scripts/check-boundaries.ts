// The shape of the web app. Each message says how to fix what it found.
import { dirname, join, relative } from "node:path";
import { Glob } from "bun";
import ts from "typescript";

// A folder may import from itself and from the folders before it.
const ORDER = ["contracts", "lib", "ui", "testing", "features", "app"];
const FILES = ["index.tsx", "queries.ts"];
const EXAMPLE = "Copy the one of src/example/notes.";
type Finding = { line: number; rule: string; message: string };
// The test of this script gives another folder.
const src = process.argv[2] ?? join(import.meta.dir, "../src");
const problems: string[] = [];
const functions = new Map<string, string[]>();
const features = new Map<string, string[]>();

/**
 * Where a file counts: area, feature, rest. The example feature is held to the rules of a feature, and
 * the files that start it to those of app/.
 */
function place(path: string): [string, string, ...string[]] {
  const [area = "", feature = "", ...rest] = path.split("/");
  if (area !== "example") return [area, feature, ...rest];
  return rest.length > 0 ? ["features", `example/${feature}`, ...rest] : ["app", feature];
}

type Report = (node: ts.Node, rule: string, message: string) => void;

const EFFECT = /^use(Layout|Insertion)?Effect$/;
const NETWORK = /^(fetch|XMLHttpRequest|WebSocket|EventSource|sendBeacon)$/;
// Text and its order. What a reader can press, type in or read as a table comes from ui/.
const PLAIN = "br code div em h2 h3 kbd li ol p pre section span strong ul".split(" ");

/** Names, also in quotes, so that `React.useEffect` and `React["useEffect"]` are the same. */
const nameOf = (node: ts.Node) =>
  ts.isIdentifier(node) || ts.isStringLiteral(node) ? node.text : undefined;

/** What no file outside contracts/ may do. */
function judgeNetwork(node: ts.Node, report: Report) {
  if (NETWORK.test(nameOf(node) ?? ""))
    report(node, "fetch", "calls the network. Use read(api.GET(…)) in the feature's queries.ts.");
}

/** The client itself, by its name: a feature's queries.ts may have it, and nothing else of the feature. */
function judgeApi(node: ts.Node, report: Report) {
  const name = ts.isImportSpecifier(node) ? (node.propertyName ?? node.name).text : "";
  if (
    name === "api" ||
    (ts.isNamespaceImport(node) && /client|api/.test(node.parent.parent.getText()))
  )
    report(
      node,
      "api-call",
      "takes the API. Put the call in a hook in queries.ts and use the hook here.",
    );
}

/** What a feature leaves to ui/, app.css and the hooks of queries.ts. */
function judgeFeature(node: ts.Node, report: Report) {
  if (EFFECT.test(nameOf(node) ?? "")) {
    report(
      node,
      "effect",
      "uses an effect (useEffect). Load data with usePages or useQuery in queries.ts, compute the rest while rendering, and act in the event handler.",
    );
  }
  if (ts.isJsxOpeningLikeElement(node)) {
    const tag = node.tagName.getText();
    const isOwn = /^[a-z]/.test(tag);
    const acts = node.attributes.properties.some((one) =>
      /^on[A-Z]/.test(one.name?.getText() ?? ""),
    );
    if (isOwn && (acts || !PLAIN.includes(tag))) {
      report(
        node,
        "bare-element",
        `uses a bare <${tag}>${acts ? " that does something" : ""}. Use the part from ../../ui (Button, RowLink, Form, …), and add one there if it is missing.`,
      );
    }
  }
  const isStyle = ts.isJsxAttribute(node) && node.name.getText() === "style";
  const isBuilt =
    ts.isJsxAttribute(node) &&
    node.name.getText() === "className" &&
    /\+|\$\{/.test(node.getText());
  const isValue = ts.isStringLiteralLike(node) && /[\w)]-\[/.test(node.text);
  if (isStyle || isBuilt || isValue) {
    report(
      node,
      "own-look",
      "gives a look of its own, or puts a class name together. Write whole class names with the values of src/app/app.css (text-body, bg-surface, gap-4), or use a part from ../../ui.",
    );
  }
}

/** Everything in a file that one of these rules is against. */
function inspect(path: string, text: string, rules: ((node: ts.Node, report: Report) => void)[]) {
  const file = ts.createSourceFile(path, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
  const found = new Map<string, Finding>();
  const report: Report = (node, rule, message) => {
    const line = file.getLineAndCharacterOfPosition(node.getStart()).line + 1;
    found.set(`${line} ${rule}`, { line, rule, message });
  };
  const visit = (node: ts.Node) => {
    for (const rule of rules) rule(node, report);
    // A plain import is not a use yet.
    const isPlainImport = ts.isImportSpecifier(node) && node.propertyName === undefined;
    if (!isPlainImport) ts.forEachChild(node, visit);
  };
  visit(file);
  return [...found.values()];
}

/**
 * Reports what has no exception. An exception is a comment `shape-allow <rule>: <why>` that covers the
 * two lines under it; guard-diff.sh sends a pull request that adds one to the owner.
 */
function judge(path: string, text: string, found: Finding[]) {
  const allowed = text.split("\n").flatMap((line, index) => {
    const rule = line.match(/(?:\/\/|\/\*) shape-allow ([\w-]+): .{10}/)?.[1];
    return rule === undefined ? [] : [{ line: index + 1, rule }];
  });
  const covers = (one: { line: number; rule: string }, finding: Finding) =>
    one.rule === finding.rule && finding.line >= one.line && finding.line <= one.line + 2;
  for (const finding of found) {
    if (!allowed.some((one) => covers(one, finding)))
      problems.push(`src/${path}:${finding.line} ${finding.message} [${finding.rule}]`);
  }
  for (const one of allowed) {
    if (!found.some((finding) => covers(one, finding))) {
      problems.push(
        `src/${path}:${one.line} allows \`${one.rule}\` and nothing under it needs that. Delete the exception.`,
      );
    }
  }
}

for (const path of [...new Glob("**/*.{ts,tsx}").scanSync(src)].sort()) {
  if (path.endsWith(".gen.ts")) continue;
  const text = await Bun.file(join(src, path)).text();
  const [area, feature, ...rest] = place(path);
  const isTest = /\.test\.tsx?$/.test(path) || area === "testing";
  const say = (message: string) => problems.push(`src/${path}: ${message}`);
  if (!ORDER.includes(area)) {
    say(`is in a folder of its own. Put it in one of these: ${ORDER.join(", ")}.`);
    continue;
  }
  if (area === "features")
    features.set(feature, [...(features.get(feature) ?? []), rest.join("/")]);

  for (const { fileName } of ts.preProcessFile(text).importedFiles) {
    if (!fileName.startsWith(".")) continue;
    const target = relative(src, join(src, dirname(path), fileName));
    // The example gets its service from `../api`, where a feature has contracts/client.
    const isExampleApi = path.startsWith("example/") && target === "example/api";
    if (isExampleApi || target === dirname(path)) continue;
    const [toArea, toFeature, ...toRest] = place(target);
    if (target.startsWith("example/") && !path.startsWith("example/")) {
      say("imports the example. Copy what you need from it; it is not part of the product.");
    } else if (toArea === "testing" && !isTest) say("imports testing/ outside a test.");
    else if (ORDER.indexOf(toArea) > ORDER.indexOf(area)) {
      say(
        `imports ${fileName}. ${area}/ comes before ${toArea}/ (${ORDER.join(" < ")}). Move the shared part down, or pass it in as a prop.`,
      );
    }
    if (area === "features" && toArea === area && toFeature !== feature && toRest.length > 0) {
      say(
        `reaches into the feature ${toFeature}. Import from "../${toFeature}", and export there what others may use.`,
      );
    }
  }

  if (isTest) continue;
  const rules = area === "contracts" ? [] : [judgeNetwork];
  if (area === "features") rules.push(judgeFeature);
  if (area === "features" && rest.join("/") !== "queries.ts") rules.push(judgeApi);
  judge(path, text, inspect(path, text, rules));
  for (const [, name = ""] of text.matchAll(/^(?:export )?(?:async )?function (\w+)/gm)) {
    // The example is copied on purpose.
    if (!path.startsWith("example/")) functions.set(name, [...(functions.get(name) ?? []), path]);
  }
}

for (const path of new Glob("**/*.{css,scss}").scanSync(src)) {
  if (path !== "app/app.css")
    problems.push(
      `src/${path}: styles are only in app/app.css. Use its classes in the part itself.`,
    );
}
for (const [name, paths] of functions) {
  if (paths.length > 1) {
    problems.push(
      `function ${name} is in ${paths.map((p) => `src/${p}`).join(" and ")}. Keep one, in lib/ or ui/, and import it.`,
    );
  }
}
for (const [feature, files] of features) {
  const folder = feature.startsWith("example/") ? `src/${feature}` : `src/features/${feature}`;
  for (const file of FILES) {
    if (!files.includes(file)) problems.push(`${folder}/${file} is missing. ${EXAMPLE}`);
  }
  const [router, from] = feature.startsWith("example/")
    ? ["example/router.tsx", feature.replace("example/", "./")]
    : ["app/router.tsx", `../features/${feature}`];
  if (!(await Bun.file(join(src, router)).text()).includes(`from "${from}"`)) {
    problems.push(
      `${folder} is in no menu and has no address. Add its nav and routes to src/${router}.`,
    );
  }
  if (!files.some((file) => file.endsWith(".test.tsx"))) {
    problems.push(`${folder} has no .test.tsx. ${EXAMPLE}`);
  }
}

if (problems.length > 0) {
  console.error(problems.join("\n"));
  process.exit(1);
}
console.log("boundaries: ok");
