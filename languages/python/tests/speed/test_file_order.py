import ast
import importlib
import unittest

fakes = importlib.import_module("honesty.fakes")
fake_names = importlib.import_module("honesty.fake_names")

NO_ALIASES: tuple[dict[str, str], dict[str, str]] = ({}, {})


def decorator(source: str) -> ast.expr:
    return ast.parse(source, mode="eval").body


class FileOrderTest(unittest.TestCase):
    def test_a_mark_adds_nothing_to_the_same_mark_elsewhere(self) -> None:
        aliases = ({"pytest_freezer": "pytest_freezer"}, {})
        plain = decorator("pytest.mark.vcr")
        before = fakes.expression_kinds(plain, NO_ALIASES)
        both = fakes.expression_kinds(decorator("pytest_freezer.mark.vcr"), aliases)
        after = fakes.expression_kinds(plain, NO_ALIASES)
        self.assertEqual(before, {fake_names.NETWORK})
        self.assertLess(before, both)
        self.assertEqual(after, before)
