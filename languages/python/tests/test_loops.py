import ast
import unittest
from types import SimpleNamespace
from unittest.mock import patch

from tests import rules_path  # noqa: F401
from smells import loops


def skipped(source):
    tree = ast.parse(source)
    parents = {
        id(child): node
        for node in ast.walk(tree)
        for child in ast.iter_child_nodes(node)
    }
    call = next(
        node
        for node in ast.walk(tree)
        if isinstance(node, ast.Call) and getattr(node.func, "id", None) == "q"
    )
    context = SimpleNamespace(parents=parents, aliases=({}, {}), tree=tree)
    loop = loops.enclosing_loop(call, parents)
    with patch.object(loops, "is_chunked", return_value=False):
        return loops.skipped_loop(call, loop, None, context, {id(loop): False})


class LeavingBranchTest(unittest.TestCase):
    def test_a_call_that_leaves_its_loop_is_skipped(self):
        self.assertTrue(skipped("def f(xs):\n    for i in xs:\n        return q(i)"))

    def test_a_call_per_item_is_not(self):
        self.assertFalse(skipped("def f(xs):\n    for i in xs:\n        q(i)"))
        self.assertFalse(skipped("def f(xs):\n    return [q(i) for i in xs]"))


if __name__ == "__main__":
    unittest.main()
