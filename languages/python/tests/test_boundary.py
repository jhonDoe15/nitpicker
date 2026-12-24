import ast
import unittest

from tests import rules_path  # noqa: F401
from affixes.boundary import ends_with_boundary


def ends(source, constants=None):
    return ends_with_boundary(ast.parse(source, mode="eval").body, constants or {})


class BoundaryTest(unittest.TestCase):
    def test_a_literal_must_end_with_a_boundary_character(self):
        self.assertTrue(ends("'src/'"))
        self.assertFalse(ends("'src'"))

    def test_the_last_part_of_a_concatenation_decides(self):
        self.assertTrue(ends("root + '/'"))
        self.assertFalse(ends("'/' + 'lib'"))

    def test_a_separator_or_a_joined_path_ends_at_a_boundary(self):
        self.assertTrue(ends("root + os.sep"))
        self.assertTrue(ends("os.path.join(root, '')"))

    def test_a_module_constant_is_read_through_its_value(self):
        self.assertFalse(ends("PREFIX", {"PREFIX": ast.Constant("src")}))


if __name__ == "__main__":
    unittest.main()
