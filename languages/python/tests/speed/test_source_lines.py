import ast
import importlib
import unittest
from types import SimpleNamespace

source_lines = importlib.import_module("adapters.facts.trees.source_lines")

SOURCES = (
    "total = price * quantity + tax\n",
    "größe = 'ä€' + 名前\r\nresult = [größe,\r\n          '🙂']\r\n",
    "a = 1\x0c\nb = call(a,\x0c\n         'x\u2028y', 'z\x0b')\n",
    "old = 1\rmac = (old +\r       2)",
    "def f(a, *b):\n    return '''first\n    second\n    third'''\n",
)
POSITIONED = (ast.expr, ast.stmt, ast.arg)


class SourceLinesTest(unittest.TestCase):
    def test_a_segment_is_the_one_the_standard_library_cuts(self) -> None:
        nodes = [
            (source, node)
            for source in SOURCES
            for node in ast.walk(ast.parse(source))
            if isinstance(node, POSITIONED)
        ]
        cut = [source_lines.SourceLines(source).segment(node) for source, node in nodes]
        standard = [ast.get_source_segment(source, node) for source, node in nodes]
        self.assertEqual(cut, standard)

    def test_a_node_without_an_end_has_no_segment(self) -> None:
        node = SimpleNamespace(
            lineno=1, col_offset=0, end_lineno=None, end_col_offset=None
        )
        self.assertIsNone(source_lines.SourceLines("a\n").segment(node))

    def test_token_lines_also_break_at_a_form_feed(self) -> None:
        self.assertEqual(
            source_lines.SourceLines("a\x0cb\n").all_boundaries, ["a\x0c", "b\n"]
        )


if __name__ == "__main__":
    unittest.main()
