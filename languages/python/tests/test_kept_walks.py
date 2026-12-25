import ast
import copy
import unittest

from tests import rules_path  # noqa: F401
from walking.kept import forget, kept_walks

SOURCE = "def f(a, b=1):\n    for item in a:\n        yield item.name + b\n"


class KeptWalksTest(unittest.TestCase):
    def test_walks_and_children_come_in_the_standard_order(self):
        tree = ast.parse(SOURCE)
        walked = list(ast.walk(tree))
        children = [list(ast.iter_child_nodes(node)) for node in walked]
        with kept_walks():
            for _ in range(2):
                self.assertEqual(list(ast.walk(tree)), walked)
                self.assertEqual([list(ast.iter_child_nodes(node)) for node in walked], children)

    def test_a_changed_copy_is_walked_as_it_is_now(self):
        tree = ast.parse(SOURCE)
        with kept_walks():
            list(ast.walk(tree))
            changed = copy.deepcopy(tree)
            changed.body[0].body = [ast.Pass()]
            self.assertIn("Pass", [type(node).__name__ for node in ast.walk(changed)])

    def test_a_forgotten_tree_is_walked_again(self):
        tree = ast.parse("a = 1\n")
        with kept_walks():
            list(ast.walk(tree))
            tree.body = []
            forget()
            self.assertEqual(list(ast.walk(tree)), [tree])

    def test_the_standard_functions_come_back_after_a_failure(self):
        walk, children = ast.walk, ast.iter_child_nodes
        with self.assertRaises(ValueError), kept_walks():
            raise ValueError("stop")
        self.assertIs(ast.walk, walk)
        self.assertIs(ast.iter_child_nodes, children)


if __name__ == "__main__":
    unittest.main()
