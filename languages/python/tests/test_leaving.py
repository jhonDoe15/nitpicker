import ast
import textwrap
import unittest
from types import SimpleNamespace

from tests import rules_path  # noqa: F401
from smells.leaving import leaves_loops

ALIASES = ({"suppress": "contextlib.suppress"}, {})


def parents_of(tree):
    return {
        id(child): node
        for node in ast.walk(tree)
        for child in ast.iter_child_nodes(node)
    }


def once(body, source="for i in xs:"):
    indented = textwrap.indent(textwrap.dedent(body).strip(), "    " * 2)
    tree = ast.parse(f"async def f(xs):\n    {source}\n{indented}\n")
    call = next(
        node
        for node in ast.walk(tree)
        if isinstance(node, ast.Call) and getattr(node.func, "id", None) == "q"
    )
    project = SimpleNamespace(contexts={}, locate=lambda _: None, memo=lambda _, build: build(None))
    context = SimpleNamespace(
        tree=tree, parents=parents_of(tree), aliases=ALIASES, path="a.py", project=project
    )
    return leaves_loops(call, context)


class LeavingTest(unittest.TestCase):
    def assert_once(self, *bodies):
        for body in bodies:
            with self.subTest(body=body):
                self.assertTrue(once(body))

    def assert_per_item(self, *bodies):
        for body in bodies:
            with self.subTest(body=body):
                self.assertFalse(once(body))

    def test_work_before_a_return_raise_or_break_runs_once(self):
        self.assert_once(
            "q(i)\nreturn i",
            "return q(i)",
            "raise ValueError(q(i))",
            "if i:\n    q(i)\n    break",
        )

    def test_work_that_a_pass_can_follow_runs_per_item(self):
        self.assert_per_item(
            "q(i)",
            "q(i)\ncontinue",
            "if i:\n    q(i)\nelse:\n    return i",
            "q(i)\nif i:\n    continue\nreturn i",
        )

    def test_a_branch_counts_when_each_side_leaves(self):
        self.assert_once(
            "q(i)\nif i:\n    return 1\nelif i > 2:\n    return 2\nelse:\n    return 3",
            "if q(i):\n    return 1\nreturn 2",
        )
        self.assert_per_item("if q(i):\n    return 1")

    def test_a_long_chain_of_branches_is_followed(self):
        links = "\n".join(f"elif i == {n}:\n    return {n}" for n in range(1, 900))
        self.assert_once(
            f"q(i)\nif i == 0:\n    return 0\n{links}\nelse:\n    return 1"
        )

    def test_a_finally_goes_on_to_where_the_code_before_it_was_going(self):
        self.assert_per_item(
            "try:\n    if i:\n        continue\nfinally:\n    q(i)\nreturn i",
            "try:\n    load(i)\nexcept OSError:\n    continue\nfinally:\n    q(i)\nreturn i",
        )
        self.assert_once(
            "try:\n    return i\nfinally:\n    q(i)",
            "try:\n    load(i)\nfinally:\n    q(i)\nreturn i",
            "try:\n    continue\nfinally:\n    q(i)\n    return i",
        )

    def test_an_exception_goes_to_the_handlers(self):
        self.assert_once(
            "try:\n    q(i)\n    return i\nexcept OSError:\n    raise",
            "try:\n    q(i)\nexcept OSError:\n    return 1\nelse:\n    return 2",
        )
        self.assert_per_item(
            "try:\n    q(i)\n    return i\nexcept OSError:\n    pass",
            "try:\n    q(i)\n    return i\nfinally:\n    if i:\n        continue",
            "with suppress(OSError):\n    q(i)\n    return i",
        )

    def test_statements_after_it_are_followed(self):
        self.assert_once(
            "q(i)\nwith lock:\n    return i",
            "q(i)\nfor part in i:\n    if part:\n        continue\nreturn i",
            "q(i)\nwhile i:\n    break\nreturn i",
            "q(i)\ntry:\n    return i\nexcept OSError:\n    return None",
        )
        self.assert_per_item(
            "q(i)\nwith suppress(OSError):\n    return i",
            "q(i)\nfor part in i:\n    return part",
            "q(i)\nmatch i:\n    case 1:\n        return i",
        )

    def test_a_header_is_followed_by_its_body(self):
        self.assert_once(
            "with q(i):\n    return i",
            "for part in q(i):\n    pass\nreturn i",
            "match q(i):\n    case 1:\n        pass\nreturn i",
        )
        self.assert_per_item("match q(i):\n    case 1:\n        return i")

    def test_every_loop_around_it_has_to_end(self):
        self.assert_once("for j in i:\n    q(j)\n    return j")
        self.assert_per_item(
            "for j in i:\n    q(j)\n    break",
            "for j in i:\n    return [k for k in [lambda: q(j)]]",
        )
        self.assert_once("for j in i:\n    q(j)\n    break\nreturn i")

    def test_the_test_of_a_loop_and_a_function_in_it_run_per_item(self):
        self.assertFalse(once("return 1", "while q(xs):"))
        self.assert_per_item("def g():\n    return q(i)\nreturn g")


if __name__ == "__main__":
    unittest.main()
