import ast
import importlib
import unittest

names = importlib.import_module("errors.cancellation.names")
shared = importlib.import_module("concurrency.shared")

BINDINGS = {
    "import trio": (True, "trio"),
    "import trio as t": (False, None),
    "from trio import Cancelled as trio": (True, "trio.Cancelled"),
    "from elsewhere import *": (True, None),
    "def trio(): pass": (True, None),
    "class trio: pass": (True, None),
    "async def trio(): pass": (True, None),
    "for trio in items: pass": (True, None),
    "try: pass\nexcept E as trio: pass": (True, None),
    "del trio": (True, None),
    "global trio": (True, None),
    "print(trio)": (False, None),
    "def inner():\n    trio = 1": (False, None),
}
DECLARED = """
def outer():
    global a, b
    nonlocal c
    def inner():
        global d
"""


class ScopeNamesTest(unittest.TestCase):
    def test_what_a_scope_binds_a_name_to(self) -> None:
        found = {text: names.binding_in(ast.parse(text), "trio") for text in BINDINGS}
        self.assertEqual(found, BINDINGS)

    def test_a_name_assigned_once_is_an_alias_of_its_value(self) -> None:
        found, (kind, value) = names.binding_in(ast.parse("trio = other.trio"), "trio")
        self.assertEqual(
            (found, kind, ast.unparse(value)), (True, "alias", "other.trio")
        )

    def test_a_parameter_binds_its_name(self) -> None:
        function = ast.parse("def f(trio): pass").body[0]
        self.assertEqual(names.binding_in(function, "trio"), (True, None))

    def test_a_nonlocal_statement_binds_its_name(self) -> None:
        function = ast.parse("def f(): nonlocal trio").body[0]
        self.assertEqual(names.binding_in(function, "trio"), (True, None))

    def test_a_function_declares_what_its_own_statements_name(self) -> None:
        function = ast.parse(DECLARED).body[0]
        kinds = (ast.Global, ast.Nonlocal, (ast.Global, ast.Nonlocal))
        found = [shared.declared_names(function, kind) for kind in kinds]
        self.assertEqual(found, [{"a", "b"}, {"c"}, {"a", "b", "c"}])


if __name__ == "__main__":
    unittest.main()
