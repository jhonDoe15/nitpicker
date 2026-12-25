import ast
import unittest
from types import SimpleNamespace

from tests import rules_path  # noqa: F401
from checks.common import import_aliases
from recursion import check


def reported(source):
    tree = ast.parse(source)
    parents = {
        id(child): node for node in ast.walk(tree) for child in ast.iter_child_nodes(node)
    }
    limits = SimpleNamespace(tree=ast.parse("LIMIT = 6\nCHANGED = 6\nCHANGED = 7\n"), path="limits.py")
    project = SimpleNamespace(
        contexts={"limits.py": limits},
        locate=lambda dotted: ("limits.py", dotted.removeprefix("limits.")),
        memo=lambda _, build: build(None),
    )
    context = SimpleNamespace(
        tree=tree,
        parents=parents,
        aliases=import_aliases(tree),
        tests=False,
        path="a.py",
        project=project,
    )
    return len(check.check(context))


HEAD = "MAX = 5\n"
BOUNDED = {
    "leaves past the limit": "def f(n, depth=0):\n    if depth > MAX or n is None:\n        return False\n    return f(n.up, depth + 1)",
    "raises past the limit": "def f(n, depth=0):\n    if depth >= 20:\n        raise ValueError(n)\n    return f(n.up, depth=depth + 1)",
    "runs below the limit": "def f(n, depth):\n    if depth < MAX and n.up:\n        f(n.up, 1 + depth)",
    "in a condition": "def f(n, depth):\n    return depth < MAX and f(n.up, depth + 1)",
    "in a choice": "def f(n, depth):\n    return None if depth > MAX else f(n.up, depth + 1)",
    "over every child": "def f(n, depth):\n    if not depth <= MAX:\n        return []\n    return [x for c in n for x in f(c, depth + 1)]",
    "through another function": "def f(n, depth):\n    if depth > MAX:\n        return 0\n    return g(depth, n)\ndef g(level, n):\n    return f(n.up, level + 1)",
    "in a method": "class A:\n    def f(self, n, depth):\n        if depth > MAX:\n            return 0\n        return self.f(n.up, depth + 1)",
}
BOUNDED["limit of another module"] = (
    "from limits import LIMIT\ndef f(n, depth):\n    if depth > LIMIT:\n        return 0\n    return f(n.up, depth + 1)"
)
BOUNDED["only at the first depth"] = "def f(n, depth=0):\n    return f(n.up, depth + 1) if n and depth == 0 else None"
BOUNDED["leaves at every other depth"] = "def f(n, depth=0):\n    if depth != 0:\n        return 0\n    return f(n.up, depth + 1)"
UNBOUNDED = {
    "limit from a parameter with the name of a constant": (
        "def f(n, depth, MAX):\n    if depth > MAX:\n        return 0\n    return f(n.up, depth + 1, MAX)"
    ),
    "limit past the stack for two functions": (
        "def f(n, depth):\n    if depth > 500:\n        return 0\n    return g(n, depth)\n"
        "def g(n, depth):\n    return f(n.up, depth + 1)"
    ),
    "limit past the stack in a generator": (
        "def f(n, depth):\n    if depth > 500:\n        return 0\n    return sum(f(c, depth + 1) for c in n)"
    ),
    "counter hidden by a lambda": (
        "def f(n, depth):\n    if depth > MAX:\n        return 0\n    return (lambda depth: f(n, depth + 1))(0)"
    ),
    "counter set by a pattern": (
        "def f(n, depth):\n    if depth > MAX:\n        return 0\n    match n:\n"
        "        case {'depth': depth}:\n            return f(n, depth + 1)"
    ),
    "counter set by a handler": (
        "def f(n, depth):\n    if depth > MAX:\n        return 0\n    try:\n        n()\n"
        "    except ValueError as depth:\n        return f(n, depth + 1)"
    ),
    "handed on unchanged": "def f(n, depth):\n    if depth > MAX:\n        return 0\n    return f(n.up, depth)",
    "counted but never compared": "def f(n, depth):\n    if n is None:\n        return 0\n    return f(n.up, depth + 1)",
    "starts again": "def f(n, depth=0):\n    if depth > MAX:\n        return 0\n    return f(n.up)",
    "one call starts again": "def f(n, depth=0):\n    if depth > MAX:\n        return 0\n    f(n.left, depth + 1)\n    return f(n.right)",
    "dropped on the way": "def f(n, depth=0):\n    if depth > MAX:\n        return 0\n    return g(n)\ndef g(n):\n    return f(n.up)",
    "limit from the caller": "def f(n, depth, most):\n    if depth > most:\n        return 0\n    return f(n.up, depth + 1, most)",
    "limit past the stack": "def f(n, depth):\n    if depth > 100000:\n        return 0\n    return f(n.up, depth + 1)",
    "limit that changes": "MAX = 9\ndef f(n, depth):\n    if depth > MAX:\n        return 0\n    return f(n.up, depth + 1)",
    "limit of another module that changes": "from limits import CHANGED\ndef f(n, depth):\n    if depth > CHANGED:\n        return 0\n    return f(n.up, depth + 1)",
    "goes on past the limit": "def f(n, depth):\n    if depth > MAX:\n        print(n)\n    return f(n.up, depth + 1)",
    "compared after the call": "def f(n, depth):\n    f(n.up, depth + 1)\n    if depth > MAX:\n        return 0",
    "compared for some nodes": "def f(n, depth):\n    if depth > MAX and n.big:\n        return 0\n    return f(n.up, depth + 1)",
    "counter that is set back": "def f(n, depth):\n    if depth > MAX:\n        return 0\n    depth = 0\n    return f(n.up, depth + 1)",
    "counts down from any number": "def f(n):\n    if n < 1:\n        return 1\n    return n * f(n - 1)",
    "handed to map": "def f(n, depth=0):\n    if depth > MAX:\n        return 0\n    return list(map(f, n))",
    "a cycle beside the counted one": "def f(n, depth):\n    if depth > MAX:\n        return 0\n    g(n, depth)\n    return f(n.up, depth + 1)\ndef g(n, depth):\n    return g(n.up, depth)",
}


class BoundedRecursionTest(unittest.TestCase):
    def test_a_recursion_that_stops_at_a_fixed_depth_is_left_alone(self):
        for name, source in BOUNDED.items():
            with self.subTest(name):
                self.assertEqual(reported(HEAD + source), 0)

    def test_any_other_recursion_is_reported(self):
        for name, source in UNBOUNDED.items():
            with self.subTest(name):
                self.assertGreater(reported(HEAD + source), 0)

    def test_functions_that_call_each_other_twice_are_read_in_a_moment(self):
        steps = "".join(
            f"def f{at + 1}(n, d):\n    f{at}(n, d)\n    f{at}(n, d)\n" for at in range(200)
        )
        self.assertGreater(reported(f"def f0(n, d):\n    f200(n, d)\n{steps}"), 0)


if __name__ == "__main__":
    unittest.main()
