import json
import os
import unittest
from importlib import metadata
from unittest import mock

from tests import rules_path  # noqa: F401
from index.project import Project
from library_versions.behaviours import behaviour_answer, release_answer

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
CASES = os.path.join(ROOT, "shared", "library-behaviours", "fixtures", "range-cases.json")
BEHAVIOUR = "torch/load-unpickles-by-default"
BELOW_2_6 = [{"from": [0, 0, 0], "before": [2, 6, 0]}]


def release(text):
    return [int(part) for part in text.split(".")]


def spans_of(versions):
    spans = []
    for text in versions.split("||"):
        span = {"from": [0, 0, 0]}
        for bound in text.split():
            if bound.startswith(">="):
                span["from"] = release(bound[2:])
            else:
                span["before"] = release(bound[1:])
        spans.append(span)
    return spans


def answer_with(installed, declared="unknown", options=None):
    behaviour = {"library": "torch", "spans": BELOW_2_6, "declared": declared}
    if options is None:
        options = {"libraryBehaviours": {BEHAVIOUR: behaviour}}
    found = {"return_value": installed}
    if installed is None:
        found = {"side_effect": metadata.PackageNotFoundError("torch")}
    with mock.patch.object(metadata, "version", **found):
        return behaviour_answer(Project(options, []), BEHAVIOUR)


class LibraryVersionsTest(unittest.TestCase):
    def test_a_release_answers_as_the_shared_cases_say(self):
        with open(CASES, encoding="utf-8") as handle:
            cases = json.load(handle)
        for case in cases:
            with self.subTest(case):
                answer = release_answer(spans_of(case["versions"]), case["version"])
                self.assertEqual(answer, case["answer"])

    def test_python_builds_and_prereleases_count_as_their_release(self):
        self.assertEqual(release_answer(BELOW_2_6, "2.5.1+cu121"), "holds")
        self.assertEqual(release_answer(BELOW_2_6, "2.5.1.post2"), "holds")
        self.assertEqual(release_answer(BELOW_2_6, "2.6.0a0+git1234"), "differs")
        self.assertEqual(release_answer(BELOW_2_6, "2.6.0.dev20241112"), "differs")

    def test_the_installed_version_wins_over_the_declared_one(self):
        self.assertEqual(answer_with("2.7.0", "holds"), "differs")
        self.assertEqual(answer_with("2.5.1", "differs"), "holds")

    def test_the_declared_answer_counts_when_nothing_is_installed(self):
        self.assertEqual(answer_with(None, "holds"), "holds")
        self.assertEqual(answer_with(None), "unknown")

    def test_a_behaviour_that_was_not_handed_over_is_unknown(self):
        self.assertEqual(answer_with("2.5.1", options={}), "unknown")


if __name__ == "__main__":
    unittest.main()
