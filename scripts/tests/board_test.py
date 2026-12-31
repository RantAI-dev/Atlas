"""The rules of scripts/board.py that a mistake would break without a word. scripts/check.sh runs this."""

import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import board


def pull(state="OPEN", draft=False, number=1):
    merged = f"2026-12-{number:02}T04:39:20Z" if state == "MERGED" else None
    return {"url": f"https://example.test/pull/{number}", "state": state, "isDraft": draft, "createdAt": f"2026-12-{number:02}T01:00:00Z", "mergedAt": merged}


def feature(number, slug=None, slices=(), needs=()):
    return {"number": number, "area": "Networks", "name": f"Name {number}", "stage": 1, "what": "Something", "slug": slug,
            "page": f"docs/{number}.md", "needs": set(needs),
            "slices": [{"id": (slug, name), "title": f"Title {name}", "examples": "E1", "needs": list(before)} for name, before in slices]}


FEATURES = [
    feature(1, "one", [("S1", []), ("S2", [("one", "S1")])]),
    feature(2, "two", [("S1", [("one", "S2")])]),
    feature(3, needs=[1, 2]),
]


def in_the_base(rows):
    """The rows as the base would hold them after they were written."""
    return {key: {f: board.moment(v) or v if isinstance(v, str) else v or None for f, v in row["always"].items()} for key, row in rows.items()}


class TheLine(unittest.TestCase):
    def test_names_a_slice(self):
        self.assertEqual(board.slices_named("## Intent\r\nSlice: run-a-vm S2\r\nMore."), [("run-a-vm", "S2")])

    def test_none_needs_a_reason(self):
        self.assertEqual(board.slices_named("Slice: none, a spec"), [])
        for text in ("Slice: none", "Slice: none, ", "Slice:", "Slice: run-a-vm", "no line at all", None):
            with self.assertRaises(board.Problem, msg=text):
                board.slices_named(text)

    def test_an_example_in_a_code_block_or_a_comment_is_not_the_line(self):
        text = "Slice: none, chore\n```\nSlice: run-a-vm S1\n```\n<!--\nSlice: run-a-vm S3\n-->"
        self.assertEqual(board.slices_named(text), [])

    def test_the_template_as_it_is_does_not_count(self):
        with self.assertRaises(board.Problem):
            board.slices_named((board.ROOT / ".github/pull_request_template.md").read_text())


class PullRequests(unittest.TestCase):
    def read(self, *pulls):
        real, board.run = board.run, lambda *command: json.dumps(pulls)
        try:
            return board.read_pulls()
        finally:
            board.run = real

    def test_a_stranger_does_not_move_the_board(self):
        ours = pull() | {"body": "Slice: one S1", "isCrossRepository": False}
        self.assertEqual(self.read(ours)[0], {("one", "S1"): [ours]})
        self.assertEqual(self.read(ours | {"isCrossRepository": True}), ({}, []))
        self.assertEqual(self.read(ours | {"state": "CLOSED"}), ({}, []))

    def test_a_merged_one_that_lost_its_line_is_reported(self):
        lost = pull("MERGED") | {"body": "nothing", "isCrossRepository": False, "createdAt": "2027-01-02T00:00:00Z"}
        self.assertEqual(self.read(lost), ({}, [lost["url"]]))


class Progress(unittest.TestCase):
    def test_follows_the_pull_requests(self):
        self.assertEqual(board.progress([])[0], "Todo")
        self.assertEqual(board.progress([pull(draft=True)])[0], "In Progress")
        self.assertEqual(board.progress([pull(draft=True), pull()])[0], "In Review")

    def test_a_later_pull_request_does_not_open_a_slice_again(self):
        state, shown = board.progress([pull(number=9), pull("MERGED", number=3)])
        self.assertEqual((state, shown["url"][-1]), ("Done", "3"))

    def test_a_feature_is_in_acceptance_only_with_its_last_slice(self):
        self.assertEqual(board.feature_progress([]), "Planned")
        self.assertEqual(board.feature_progress(["Todo", "Todo"]), "Planned")
        self.assertEqual(board.feature_progress(["Done", "Todo"]), "Building")
        self.assertEqual(board.feature_progress(["Done", "Done"]), "In Acceptance")


class TheBoard(unittest.TestCase):
    def test_only_what_is_not_done_blocks(self):
        rows = board.board(FEATURES, {("one", "S1"): [pull("MERGED")]}, "https://example.test")
        self.assertEqual(rows["Tasks", "ATL-1-S2"]["always"]["Blocked by (tasks)"], set())
        self.assertEqual(rows["Tasks", "ATL-2-S1"]["always"]["Blocked by (tasks)"], {("Tasks", "ATL-1-S2")})
        self.assertEqual(rows["Features", "ATL-2"]["always"]["Blocked by (features)"], {("Features", "ATL-1")})
        self.assertEqual(rows["Features", "ATL-3"]["always"]["Blocked by (features)"], {("Features", "ATL-1"), ("Features", "ATL-2")})

    def test_written_once_it_has_nothing_left_to_write(self):
        rows = board.board(FEATURES, {("one", "S1"): [pull("MERGED")]}, "https://example.test")
        self.assertEqual(board.differences(rows, in_the_base(rows)), ([], {}, []))

    def test_what_a_person_decided_stays(self):
        rows = board.board(FEATURES, {("one", "S2"): [pull("MERGED")]}, "https://example.test")
        have = in_the_base(rows)
        have["Tasks", "ATL-1-S1"]["Status"] = "Blocked"
        have["Tasks", "ATL-1-S2"]["Status"] = "Blocked"
        have["Features", "ATL-1"]["Status"] = "Killed"
        _, update, _ = board.differences(rows, have)
        self.assertEqual(update, {("Tasks", "ATL-1-S2"): {"Status": "Done"}})

    def test_an_area_moves_on_until_a_person_says_more(self):
        rows = {("Modules", "Networks"): {"always": {"Status": "Development"}, "new": {}}}
        self.assertTrue(board.differences(rows, {("Modules", "Networks"): {"Status": "Planned"}})[1])
        self.assertFalse(board.differences(rows, {("Modules", "Networks"): {"Status": "Active"}})[1])

    def test_a_row_of_a_person_is_not_reported_and_a_lost_one_is(self):
        rows = board.board(FEATURES, {}, "https://example.test")
        have = in_the_base(rows) | {("Tasks", "ATL-1-S9"): {}, ("Tasks", "BUG-7"): {}}
        self.assertEqual(board.differences(rows, have)[2], [("Tasks", "ATL-1-S9")])

    def test_a_cell_reads_back_as_it_was_written(self):
        self.assertEqual(board.plain("[https://a.test/x](https://a.test/x)"), "https://a.test/x")
        self.assertEqual(board.plain("2026-12-31T11:39:00.000+07:00"), board.moment("2026-12-31T04:39:20Z"))
        self.assertEqual(board.plain(["Todo"]), "Todo")
        self.assertIsNone(board.plain([]))


if __name__ == "__main__":
    unittest.main()
