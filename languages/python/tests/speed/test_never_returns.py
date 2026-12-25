import importlib
import itertools
import tempfile
import unittest
from pathlib import Path

nitpicker_rules = importlib.import_module("rules.nitpicker_rules")
leaving = importlib.import_module("smells.leaving")
raising = importlib.import_module("smells.raising")

SOURCE = """
def a(x):
    if x:
        b(x)
    raise ValueError(x)
def b(x):
    a(x)
def c(x):
    d(x)
def d(x):
    c(x)
def e(x):
    b(x)
a(1)
b(1)
c(1)
d(1)
e(1)
"""
RAISES = {"a": True, "b": True, "c": False, "d": False, "e": True}


def asked_in(order: tuple[str, ...], path: str) -> dict[str, object]:
    context = nitpicker_rules.build_project([path], {}).contexts[path]
    calls = {
        node.value.func.id: node.value for node in context.tree.body[len(RAISES) :]
    }
    return {
        name: raising.never_returns(calls[name], context, leaving.always_leaves)
        for name in order
    }


class NeverReturnsTest(unittest.TestCase):
    def test_the_answer_does_not_depend_on_who_asks_first(self) -> None:
        orders = list(itertools.permutations(RAISES))
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "stops.py"
            path.write_text(SOURCE, encoding="utf-8")
            found = [asked_in(order, str(path)) for order in orders]
        self.assertEqual(found, [RAISES] * len(orders))

    def test_a_question_that_failed_leaves_no_answer(self) -> None:
        answers = raising.Answers()
        answers.known["earlier"] = False
        with self.assertRaises(RecursionError), answers.deciding("outer"):
            answers.known["inner"] = False
            raise RecursionError
        self.assertEqual(answers.known, {"earlier": False})


if __name__ == "__main__":
    unittest.main()
