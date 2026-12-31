#!/usr/bin/env python3
"""The board: what can be built, what is being built and what is done. Nobody types a status.

The work is written down in the repository: the features in docs/plan/product-map.md, the slices in the
specs. How far each slice is follows from its pull requests on GitHub, which name it in one line of their
description. The Lark base is a copy of both for people who do not open the repository.

  scripts/board.py                    how far each spec is, and which slices can start now
  scripts/board.py line < text        exit 0 when a pull request's description says which slice it is
  scripts/board.py lark [--yes]       what differs in Lark; with --yes, write it

The line is `Slice: <slug> S<n>`, or `Slice: none, <why>` for a change that is not a slice.

  no pull request -> Todo · draft -> In Progress · open -> In Review · merged -> Done

A status that only a person gives (PERSONS below) is left alone, and so are
the people, the priority and every row this script did not make. It never deletes a row.

Lark needs lark-cli, logged in, and in the environment or in .env, never in a commit:
  LARK_BASE_TOKEN, LARK_PRODUCT   the base, and this repository's name in its Products table
  LARK_AS                         user (default) or bot
  LARK_OWNER, LARK_ACCEPTOR, LARK_ASSIGNEE   names in its People table, given to new rows only
"""

import fcntl
import json
import os
import re
import subprocess
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MAIN = "origin/main"
PREFIX = "ATL"
SINCE = "2026-12-31T10:30:00Z"  # pull requests older than the rule have no line
SLICE_LINE = re.compile(r"^Slice:[ \t]*(.*?)[ \t]*$", re.M)

# What a person decides. The script does not write over these.
PERSONS = {
    "Tasks": {"Blocked", "Cancelled"},
    "Features": {"Idea", "Dev Complete", "Fixing", "Released", "Killed"},
    "Modules": {"Active", "Maintenance", "Deprecated"},
}


class Problem(Exception):
    """Something the person who runs this has to put right."""


def run(*command, cwd=ROOT):
    done = subprocess.run(command, cwd=cwd, capture_output=True, text=True, check=False)
    if done.returncode != 0:
        said = (done.stderr.strip() or done.stdout.strip())[-600:]
        raise Problem(f"{' '.join(command[:3])} failed: {said}")
    return done.stdout


# ---- The repository and GitHub ----------------------------------------------------------------------


def read_features():
    """The product map, with the slices of each feature that has a spec."""
    slug_of = {}
    for spec in sorted((ROOT / "docs/specs").glob("*.md")):
        number = re.search(r"^Product map: (\d+)$", spec.read_text(), re.M)
        if number:
            slug_of[int(number[1])] = spec.stem
    brief_of = {}
    for brief in sorted((ROOT / "docs/briefs").glob("*.md")):
        number = re.search(r"^Product map: (\d+)$", brief.read_text(), re.M)
        if number:
            brief_of[int(number[1])] = brief.stem

    features = []
    for line in run("scripts/product-map.sh", "list").splitlines():
        number, area, name, _, needs, stage, what = line.split("\t")
        number, slug = int(number), slug_of.get(int(number))
        page = f"docs/specs/{slug}.md" if slug else f"docs/briefs/{brief_of[number]}.md"
        features.append({
            "number": number, "area": area, "name": name, "stage": int(stage), "what": what, "slug": slug, "page": page,
            "needs": {int(n) for n in re.findall(r"\d+", needs)}, "slices": read_slices(slug) if slug else [],
        })
    return features


def read_slices(slug):
    slices = []
    for line in run("scripts/spec.sh", "slices", slug).splitlines():
        name, title, examples, needs = line.split("\t")
        slices.append({"id": (slug, name), "title": title, "examples": examples,
                       "needs": [tuple(n.split(":")) for n in needs.split()]})
    return slices


def slices_named(description):
    """The slices a pull request says it is. Raises when the line is missing or says nothing."""
    text = (description or "").replace("\r", "")
    text = re.sub(r"<!--.*?-->|^```.*?^```", "", text, flags=re.S | re.M)  # an example in a code block is not the line
    lines = SLICE_LINE.findall(text)
    if not lines:
        raise Problem("the description has no line `Slice: <slug> S<n>`, or `Slice: none, <why>`")
    named = []
    for line in lines:
        slice_ = re.fullmatch(r"([a-z0-9-]+) (S\d+)", line)
        if slice_:
            named.append((slice_[1], slice_[2]))
        elif not re.fullmatch(r"none, .*\w.*", line):
            raise Problem(f"`Slice: {line}` is neither `<slug> S<n>` nor `none, <why>`")
    return named


def read_pulls():
    """For each slice, the pull requests that name it, and the merged ones that name nothing."""
    fields = "url,body,state,isDraft,isCrossRepository,createdAt,mergedAt"
    pulls, silent = {}, []
    for pull in json.loads(run("gh", "pr", "list", "--state", "all", "--base", "main", "--limit", "100000", "--json", fields)):
        # The repository is public: a stranger's open pull request must not move the board.
        stranger = pull["isCrossRepository"] and pull["state"] != "MERGED"
        if pull["state"] == "CLOSED" or stranger:
            continue
        try:
            named = slices_named(pull["body"])
        except Problem:
            if pull["state"] == "MERGED" and pull["createdAt"] > SINCE:
                silent.append(pull["url"])  # its description was changed after CI had read it
            continue
        for slice_ in named:
            pulls.setdefault(slice_, []).append(pull)
    return pulls, silent


def progress(pulls):
    """The status of a slice, and the pull request that shows it."""
    merged = [p for p in pulls if p["state"] == "MERGED"]
    if merged:
        return "Done", min(merged, key=lambda p: p["mergedAt"])
    ready = [p for p in pulls if not p["isDraft"]]
    if ready:
        return "In Review", max(ready, key=lambda p: p["createdAt"])
    if pulls:
        return "In Progress", max(pulls, key=lambda p: p["createdAt"])
    return "Todo", None


def feature_progress(statuses):
    if not statuses or set(statuses) == {"Todo"}:
        return "Planned"
    return "In Acceptance" if set(statuses) == {"Done"} else "Building"


# ---- What the board should say ----------------------------------------------------------------------


def board(features, pulls, site):
    """Every row the base should have: (table, key) -> {"always": fields, "new": fields for a new row only}."""
    number_of = {f["slug"]: f["number"] for f in features if f["slug"]}
    status = {s["id"]: progress(pulls.get(s["id"], [])) for f in features for s in f["slices"]}
    finished = {f["number"] for f in features if feature_progress([status[s["id"]][0] for s in f["slices"]]) == "In Acceptance"}
    rows = {}
    for f in features:
        key = f"{PREFIX}-{f['number']}"
        states = [status[s["id"]] for s in f["slices"]]
        started = [pull["createdAt"] for _, pull in states if pull]
        needs = f["needs"] | {number_of[slug] for s in f["slices"] for slug, _ in s["needs"] if slug != f["slug"]}
        page = f"{site}/blob/main/{f['page']}"
        done = f"Every example of done in {page} is shown to be true, and we have used it on our own server." if f["slug"] \
            else f"There is no spec yet, so this is only the outline. {f['what']}."
        priority = "P1 - High" if f["slug"] else "P2 - Normal" if f["stage"] == 1 else "P3 - Low"
        rows["Features", key] = {
            "always": {
                "Feature": f"{key} · {f['name']}", "Status": feature_progress([s for s, _ in states]), "Spec": page,
                "Acceptance Criteria": done, "Module": {("Modules", f["area"])}, "Started": min(started, default=None),
                "Blocked by (features)": {("Features", f"{PREFIX}-{n}") for n in needs - finished},
            },
            "new": {"Priority": priority, "Verification": "Not verified"},
        }
        for s in f["slices"]:
            state, pull = status[s["id"]]
            slug, name = s["id"]
            rows["Tasks", f"{key}-{name}"] = {
                "always": {
                    "Task": f"{key}-{name} · {s['title']}", "Status": state, "PR": pull and pull["url"],
                    "Completed": pull["mergedAt"] if state == "Done" else None, "Feature": {("Features", key)},
                    "Module": {("Modules", f["area"])},
                    "Blocked by (tasks)": {("Tasks", f"{PREFIX}-{number_of[of]}-{n}") for of, n in s["needs"] if status[of, n][0] != "Done"},
                    "Notes": f"Paste into a new thread:\nLoad the orchestrate skill and build slice {name} of docs/specs/{slug}.md\n\n"
                             f"Examples: {s['examples']}\nSpec: {page}",
                },
                "new": {"Priority": priority, "Type": "Development"},
            }
    return rows


def plain(value, key_of=None):
    """A cell as the base returns it, in the form `board` writes it."""
    if value in (None, "", []):
        return None
    if isinstance(value, list):
        if isinstance(value[0], dict):
            return {(key_of or {}).get(v["id"], ("?", v["id"])) for v in value}
        return value[0]
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", str(value)).strip()  # the base turns an address into a link
    return moment(text) or text


def moment(text):
    """A time, to the minute, so that the same moment in two time zones is equal."""
    if not re.match(r"\d{4}-\d\d-\d\d[T ]\d\d:\d\d", text or ""):
        return None
    return datetime.fromisoformat(text.replace("Z", "+00:00")).astimezone(timezone.utc).strftime("%Y-%m-%dT%H:%MZ")


def differences(rows, have):
    """What to write. `have` is (table, key) -> fields, both in the form `plain` gives."""
    create, update = [], {}
    for key, row in rows.items():
        if key not in have:
            create.append(key)
            continue
        now, changed = have[key], {}
        for field, want in row["always"].items():
            want = moment(want) or want or None if isinstance(want, str) else want or None
            if now.get(field) == want:
                continue
            if field == "Status" and now.get(field) in PERSONS[key[0]] and not (key[0] == "Tasks" and want == "Done"):
                continue
            changed[field] = want
        if changed:
            update[key] = changed
    ours = re.compile(rf"{PREFIX}-\d+(-S\d+)?")
    gone = [key for key in have if key[0] != "Modules" and key not in rows and ours.fullmatch(key[1])]
    return create, update, gone


# ---- The Lark base ----------------------------------------------------------------------------------


class Base:
    def __init__(self):
        for line in (ROOT / ".env").read_text().splitlines() if (ROOT / ".env").exists() else []:
            name, _, value = line.partition("=")
            if name.startswith("LARK_"):
                os.environ.setdefault(name, value.strip().strip('"'))
        missing = [n for n in ("LARK_BASE_TOKEN", "LARK_PRODUCT") if not os.environ.get(n)]
        if missing:
            raise Problem(f"{' and '.join(missing)} not set. A repository with no Lark base needs no `lark` step.")
        os.environ.update(LARKSUITE_CLI_NO_UPDATE_NOTIFIER="1", LARKSUITE_CLI_NO_SKILLS_NOTIFIER="1")
        self.folder = tempfile.TemporaryDirectory()
        product = [r["record_id"] for r in self.read("Products", ["Product"]) if r.get("Product") == os.environ["LARK_PRODUCT"]]
        if len(product) != 1:
            raise Problem(f"the Products table has {len(product)} rows named {os.environ['LARK_PRODUCT']}; it needs one. A person adds it.")
        self.product = product[0]
        self.people = {(r.get("Name") or "").lower(): r["record_id"] for r in self.read("People", ["Name"])}
        self.ids, self.have = {}, {}

    def call(self, what, table, *args):
        out = run("lark-cli", "base", what, "--base-token", os.environ["LARK_BASE_TOKEN"], "--table-id", table, *args,
                  "--as", os.environ.get("LARK_AS", "user"), cwd=self.folder.name)
        said = json.loads(out)
        if said.get("ok") is False:
            raise Problem(f"Lark refused {what} on {table}: {json.dumps(said.get('error'))[:400]}")
        return said.get("data", said)

    def read(self, table, fields, only_ours=False):
        args = [part for field in fields for part in ("--field-id", field)]
        if only_ours:
            args += ["--filter-json", json.dumps({"logic": "and", "conditions": [["Product", "intersects", [{"id": self.product}]]]})]
        rows, more = [], True
        while more:
            said = self.call("+record-list", table, *args, "--offset", str(len(rows)), "--format", "ndjson", "--output", "./rows.ndjson", "--overwrite")
            page = [json.loads(line) for line in (Path(self.folder.name) / "rows.ndjson").read_text().splitlines() if line]
            rows += page
            more = bool(page) and said["has_more"]
        return rows

    def load(self, rows):
        """Reads what the base has of this product."""
        found = []
        for table, id_field in (("Modules", "Module"), ("Features", "Backlog ID"), ("Tasks", "Backlog ID")):
            fields = {field for (t, _), row in rows.items() if t == table for field in row["always"]} | {id_field}
            for record in self.read(table, sorted(fields), only_ours=True):
                if not record.get(id_field):
                    continue  # a row that a person added
                key = (table, record[id_field].strip())
                if key in self.ids:
                    raise Problem(f"{table} has two rows with {key[1]}. A person removes one.")
                self.ids[key] = record["record_id"]
                found.append((key, record))
        key_of = {record_id: key for key, record_id in self.ids.items()}
        self.have = {key: {f: plain(v, key_of) for f, v in record.items() if f != "record_id"} for key, record in found}

    def cell(self, field, value):
        if isinstance(value, set):
            return [{"id": self.ids[key]} for key in sorted(value) if key in self.ids]
        return [value] if field in ("Status", "Priority", "Type", "Verification") else value

    def person(self, variable):
        name = os.environ.get(variable)
        if not name:
            return []
        if name.lower() not in self.people:
            raise Problem(f"{variable} is {name}, who is not in the People table")
        return [{"id": self.people[name.lower()]}]

    def send(self, what, table, body):
        (Path(self.folder.name) / "body.json").write_text(json.dumps(body, ensure_ascii=False))
        return self.call(what, table, "--json", "@./body.json")

    def create(self, keys, rows):
        """New rows, a table at a time, so that a link finds the row it points to."""
        people = {"Features": {"Owner": "LARK_OWNER", "Acceptor": "LARK_ACCEPTOR"}, "Tasks": {"Assignee": "LARK_ASSIGNEE"},
                  "Modules": {"Owner": "LARK_OWNER"}}
        for table in ("Modules", "Features", "Tasks"):
            wanted = [key for key in keys if key[0] == table]
            for start in range(0, len(wanted), 200):
                batch, records = wanted[start:start + 200], []
                for key in batch:
                    fields = rows[key]["always"] | rows[key]["new"]
                    record = {f: self.cell(f, v) for f, v in fields.items() if v}
                    record |= {f: self.person(v) for f, v in people[table].items()}
                    record |= {"Product": [{"id": self.product}]} | ({} if table == "Modules" else {"Backlog ID": key[1]})
                    records.append(record)
                made = self.send("+record-batch-create", table, {"create_records": records}).get("record_id_list", [])
                if len(made) != len(batch):
                    raise Problem(f"{table}: asked for {len(batch)} new rows and got {len(made)}. Look at the base before trying again.")
                self.ids.update(zip(batch, made))

    def update(self, changes):
        for table in ("Modules", "Features", "Tasks"):
            wanted = [key for key in changes if key[0] == table]
            for start in range(0, len(wanted), 200):
                batch = {self.ids[key]: {f: self.cell(f, v) for f, v in changes[key].items()} for key in wanted[start:start + 200]}
                self.send("+record-batch-update", table, {"update_records": batch})


# ---- Commands ---------------------------------------------------------------------------------------


def show(features, pulls):
    status = {s["id"]: progress(pulls.get(s["id"], []))[0] for f in features for s in f["slices"]}
    for f in features:
        if f["slices"]:
            states = [status[s["id"]] for s in f["slices"]]
            print(f"{PREFIX}-{f['number']} {f['name']}: {states.count('Done')} of {len(states)} slices done")
            for s in f["slices"]:
                if status[s["id"]] in ("In Progress", "In Review"):
                    print(f"  {status[s['id']]}: {s['id'][1]} {s['title']}")
    print("\nCan start now:")
    for f in features:
        for s in f["slices"]:
            if status[s["id"]] == "Todo" and all(status[n] == "Done" for n in s["needs"]):
                print(f"  {' '.join(s['id'])}: {s['title']}")


def mirror(features, pulls, write):
    run("git", "fetch", "--quiet", "origin", "main")
    source = ["docs/specs", "docs/briefs", "docs/plan/product-map.md", "scripts/board.py", "scripts/spec.sh", "scripts/product-map.sh"]
    if run("git", "diff", "--name-only", MAIN, "--", *source):
        raise Problem("the specs, the product map or the scripts that read them differ from main here. Lark shows what the owner merged: run this on main.")
    site = run("gh", "repo", "view", "--json", "url", "--jq", ".url").strip()
    rows = board(features, pulls, site)
    building = {f["area"] for f in features if f["slices"]}
    areas = {("Modules", area): {"always": {"Module": area, "Status": "Development" if area in building else "Planned"}, "new": {}}
             for area in dict.fromkeys(f["area"] for f in features)}
    rows = areas | rows
    # Two runs at once would both find a row missing and both add it. This holds for one machine.
    lock = open(Path(tempfile.gettempdir()) / "atlas-board.lock", "w")
    fcntl.flock(lock, fcntl.LOCK_EX)
    base = Base()
    base.load(rows)
    create, update, gone = differences(rows, base.have)
    for key in create:
        print(f"new      {key[0]}: {rows[key]['always'].get('Feature') or rows[key]['always'].get('Task') or key[1]}")
    for key, changed in update.items():
        print(f"change   {key[0]}: {key[1]}: " + "; ".join(f"{f}: {base.have[key].get(f)} -> {v}" for f, v in changed.items()))
    for key in gone:
        print(f"unknown  {key[0]}: {key[1]} is not in the repository any more. A person decides what happens to it.")
    if not write:
        print(f"\nboard: {len(create)} to add, {len(update)} to change. Nothing is written; add --yes to write.")
        return
    base.create(create, rows)
    # A new row can wait for another new row, whose id exists only now.
    late = {key: links for key in create if (links := {f: v for f, v in rows[key]["always"].items() if f.startswith("Blocked by") and v})}
    base.update(update | late)
    print(f"\nboard: {len(create)} added, {len(update)} changed")


def main(args):
    if not args or args[0] == "lark":
        pulls, silent = read_pulls()
        for url in silent:
            print(f"board: {url} is merged and has no `Slice:` line. Put it right, or its slice stays open.", file=sys.stderr)
    if args[:1] == ["line"]:
        named = slices_named(sys.stdin.read())
        for slug, name in named:
            if not (ROOT / f"docs/specs/{slug}.md").exists() or (slug, name) not in [s["id"] for s in read_slices(slug)]:
                raise Problem(f"there is no slice {slug} {name}. `scripts/spec.sh slices <slug>` lists them.")
        print("board: " + (", ".join(" ".join(n) for n in named) or "not a slice"))
    elif not args:
        show(read_features(), pulls)
    elif args[0] == "lark" and args[1:] in ([], ["--yes"]):
        mirror(read_features(), pulls, write=args[1:] == ["--yes"])
    else:
        print(__doc__)
        return 2
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except Problem as problem:
        sys.exit(f"board: {problem}")
