import ast
import unittest

from tests import rules_path  # noqa: F401
from affixes.names import is_host_name, is_location_name, module_constants, words_of


def expression(source):
    return ast.parse(source, mode="eval").body


class NamesTest(unittest.TestCase):
    def test_words_split_camel_case_snake_case_and_acronyms(self):
        self.assertEqual(words_of("baseURLPath_name"), ["base", "url", "path", "name"])

    def test_a_name_is_judged_by_its_last_word(self):
        self.assertTrue(is_host_name(expression("config.api_host")))
        self.assertFalse(is_host_name(expression("host_count")))

    def test_a_package_name_is_a_location(self):
        self.assertTrue(is_location_name(expression("package_name")))
        self.assertFalse(is_location_name(expression("user_name")))

    def test_only_a_name_assigned_once_is_a_module_constant(self):
        tree = ast.parse("ONCE = 'a'\nTWICE = 'b'\nTWICE = 'c'\nTYPED: str = 'd'\n")
        self.assertEqual(sorted(module_constants(tree)), ["ONCE", "TYPED"])


if __name__ == "__main__":
    unittest.main()
