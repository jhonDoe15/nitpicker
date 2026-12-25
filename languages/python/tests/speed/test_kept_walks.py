import ast
import copy
import importlib
import unittest

kept = importlib.import_module("rules.walking.kept")

SOURCE = "def f(a, b=1):\n    for item in a:\n        yield item.name + b\n"
Walk = tuple[list[ast.AST], list[list[ast.AST]]]


def walked_and_children(tree: ast.AST) -> Walk:
    walked = list(ast.walk(tree))
    return walked, [list(ast.iter_child_nodes(node)) for node in walked]


class KeptWalksTest(unittest.TestCase):
    def test_walks_and_children_come_in_the_standard_order(self) -> None:
        tree = ast.parse(SOURCE)
        standard = walked_and_children(tree)
        with kept.kept_walks():
            first, again = walked_and_children(tree), walked_and_children(tree)
        self.assertEqual((first, again), (standard, standard))

    def test_a_changed_copy_is_walked_as_it_is_now(self) -> None:
        tree = ast.parse(SOURCE)
        with kept.kept_walks():
            list(ast.walk(tree))
            changed = copy.deepcopy(tree)
            changed.body.append(ast.Pass())
            names = [type(node).__name__ for node in ast.walk(changed)]
        self.assertIn("Pass", names)

    def test_a_walk_is_not_kept_for_the_next_file(self) -> None:
        tree = ast.parse("a = 1\n")
        counts = []
        for _ in kept.each_file(["first", "second"]):
            counts.append(len(list(ast.walk(tree))))
            tree.body = []
        self.assertEqual(counts, [5, 1])

    def test_the_standard_functions_come_back_after_a_failure(self) -> None:
        standard = (ast.walk, ast.iter_child_nodes)
        with self.assertRaises(ValueError), kept.kept_walks():
            raise ValueError("stop")
        self.assertEqual((ast.walk, ast.iter_child_nodes), standard)


if __name__ == "__main__":
    unittest.main()
