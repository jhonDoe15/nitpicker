import ast
import os
import sys
import unittest

sys.dont_write_bytecode = True
PYTHON_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(PYTHON_ROOT, "adapters", "facts", "trees"))

from source_lines import SourceLines

SOURCES = [
    "total = price * quantity + tax\n",
    "größe = 'ä€' + 名前\r\nresult = [größe,\r\n          '🙂']\r\n",
    "a = 1\x0c\nb = call(a,\x0c\n         'x\u2028y', 'z\x0b')\n",
    "old = 1\rmac = (old +\r       2)",
    "def f():\n    return '''first\n    second\n    third'''\n",
]


class SourceLinesTest(unittest.TestCase):
    def test_a_segment_is_the_one_the_standard_library_cuts(self):
        for source in SOURCES:
            lines = SourceLines(source)
            for node in ast.walk(ast.parse(source)):
                with self.subTest(source=source, node=type(node).__name__):
                    self.assertEqual(lines.segment(node), ast.get_source_segment(source, node))

    def test_token_lines_also_break_at_a_form_feed(self):
        self.assertEqual(SourceLines("a\x0cb\n").all_boundaries, ["a\x0c", "b\n"])


if __name__ == "__main__":
    unittest.main()
