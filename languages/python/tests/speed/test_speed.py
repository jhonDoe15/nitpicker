import ast
import copy
import importlib
import json
import os
import tempfile
import unittest
from collections.abc import Iterator
from concurrent.futures.process import BrokenProcessPool
from contextlib import contextmanager
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

nitpicker_rules = importlib.import_module("rules.nitpicker_rules")
import_scan = importlib.import_module("adapters.import-scan")
forked = importlib.import_module("workers.forked")
kept = importlib.import_module("walking.kept")
source_lines = importlib.import_module("source_lines")

LIMIT = "NITPICKER_MAX_PARALLEL"
Checked = tuple[list[object], list[object]]
Walk = tuple[list[ast.AST], list[list[ast.AST]]]
FILES = {
    "shop/__init__.py": "from shop.tax import rate\n__all__ = ['rate', 1]\n",
    "shop/tax.py": "def rate():\n    return 7\n",
    "shop/broken.py": "def (:\n",
}
SOURCES = (
    "total = price * quantity + tax\n",
    "größe = 'ä€' + 名前\r\nresult = [größe,\r\n          '🙂']\r\n",
    "a = 1\x0c\nb = call(a,\x0c\n         'x\u2028y', 'z\x0b')\n",
    "old = 1\rmac = (old +\r       2)",
    "def f(a, *b):\n    return '''first\n    second\n    third'''\n",
)
POSITIONED = (ast.expr, ast.stmt, ast.arg)
TREE = "def f(a, b=1):\n    for item in a:\n        yield item.name + b\n"


class Named:
    __name__ = "named"

    @staticmethod
    def check(context: object) -> list[dict[str, object]]:
        path = getattr(context, "path", "")
        return [{"rule": "named", "path": path, "subject": "file", "line": 1}]


class Killed:
    __name__ = "killed"

    @staticmethod
    def check(_context: object) -> list[dict[str, object]]:
        os._exit(0)


def written(root: str) -> list[str]:
    for relative, text in FILES.items():
        target = Path(root) / relative
        target.parent.mkdir(exist_ok=True)
        target.write_text(text, encoding="utf-8")
    return [str(Path(root) / relative) for relative in FILES]


def checked_paths(module: type, limit: str) -> tuple[list[str], list[str]]:
    with tempfile.TemporaryDirectory() as root:
        paths = written(root)
        options = {"workerLimit": limit}
        results = nitpicker_rules.check_all(paths, options, [module])
    found = results.findings
    return [item["path"] for item in found if item["rule"] == "named"], paths[:2]


@contextmanager
def linux_with_cores(cores: int) -> Iterator[None]:
    pinned = set(range(cores))
    affinity = mock.patch("os.sched_getaffinity", create=True, return_value=pinned)
    with affinity, mock.patch("sys.platform", "linux"):
        yield


def walked_and_children(tree: ast.AST) -> Walk:
    walked = list(ast.walk(tree))
    return walked, [list(ast.iter_child_nodes(node)) for node in walked]


def nested(depth: int) -> str:
    return "def f(x):\n    return " + "+".join(["x"] * depth) + "\n"


def unparsed(item: str | int) -> Checked:
    tree = ast.parse(str(item))
    try:
        ast.unparse(tree)
    except RecursionError as error:
        return [type(error).__name__], []
    return ["read"], []


class ScanTest(unittest.TestCase):
    def test_reads_what_parses_and_names_what_a_package_exports(self) -> None:
        with tempfile.TemporaryDirectory() as root:
            written(root)
            scanned = import_scan.scan(root, list(FILES))
        package = scanned["shop/__init__.py"]
        exported = [item["names"] for item in package if item.get("exported")]
        read = ["shop/__init__.py", "shop/tax.py"]
        self.assertEqual((sorted(scanned), exported), (read, [["rate"]]))

    def test_a_segment_is_the_one_the_standard_library_cuts(self) -> None:
        nodes = [
            (source, node)
            for source in SOURCES
            for node in ast.walk(ast.parse(source))
            if isinstance(node, POSITIONED)
        ]
        cut = [source_lines.SourceLines(text).segment(node) for text, node in nodes]
        standard = [ast.get_source_segment(text, node) for text, node in nodes]
        self.assertEqual(cut, standard)

    def test_a_node_without_an_end_has_no_segment(self) -> None:
        node = SimpleNamespace(
            lineno=1, col_offset=0, end_lineno=None, end_col_offset=None
        )
        self.assertIsNone(source_lines.SourceLines("a\n").segment(node))

    def test_token_lines_also_break_at_a_form_feed(self) -> None:
        lines = source_lines.SourceLines("a\x0cb\n").all_boundaries
        self.assertEqual(lines, ["a\x0c", "b\n"])


class CheckAllTest(unittest.TestCase):
    def test_one_process_reports_every_file_that_parses_in_order(self) -> None:
        checked, expected = checked_paths(Named, "1")
        self.assertEqual(checked, expected)

    def test_two_processes_report_the_same_in_the_same_order(self) -> None:
        with linux_with_cores(2):
            checked, expected = checked_paths(Named, "2")
        self.assertEqual(checked, expected)

    def test_a_worker_that_dies_fails_the_run(self) -> None:
        with linux_with_cores(2), self.assertRaises(BrokenProcessPool):
            checked_paths(Killed, "2")

    def test_one_process_where_workers_cannot_be_started(self) -> None:
        refused = mock.patch(
            "workers.forked.ProcessPoolExecutor", side_effect=OSError("read-only")
        )
        with linux_with_cores(2), refused:
            checked, expected = checked_paths(Named, "2")
        self.assertEqual(checked, expected)

    def test_the_worker_limit_of_the_run_reaches_the_check_of_the_files(self) -> None:
        with tempfile.TemporaryDirectory() as root:
            listed = Path(root) / "files.txt"
            listed.write_text("\n".join(written(root)), encoding="utf-8")
            out = Path(root) / "rules.json"
            with mock.patch.dict(os.environ, {LIMIT: "1"}):
                nitpicker_rules.main([str(listed), str(out)])
            found = json.loads(out.read_text(encoding="utf-8"))
        self.assertEqual([item for item in found if item["line"] == 0], [])


class WorkerTest(unittest.TestCase):
    def test_two_workers_unless_the_run_sets_a_limit(self) -> None:
        limits = (None, "1", "6", "4.0", "1e1", "0x4", "", "inf", "0", "-1")
        with linux_with_cores(8):
            counts = [forked.worker_count(100, limit) for limit in limits]
        self.assertEqual(counts, [2, 1, 6, 4, 2, 2, 2, 2, 1, 2])

    def test_never_more_than_the_files_and_one_on_other_systems(self) -> None:
        with linux_with_cores(2):
            few = [forked.worker_count(items, None) for items in (0, 1, 9)]
        with mock.patch("sys.platform", "darwin"):
            other = forked.worker_count(9, "4")
        self.assertEqual((few, other), ([1, 1, 2], 1))

    def test_a_worker_whose_parent_is_gone_ends_at_once(self) -> None:
        with mock.patch("ctypes.CDLL"), mock.patch("os._exit") as ended:
            forked.start_worker(unparsed, os.getppid() + 1)
        ended.assert_called_once_with(1)

    def test_a_worker_with_its_parent_takes_the_task(self) -> None:
        with mock.patch("ctypes.CDLL"), mock.patch("os._exit") as ended:
            forked.start_worker(unparsed, os.getppid())
        self.assertEqual((ended.called, forked.run_one(1)), (False, (["read"], [])))

    def test_a_deep_file_reads_the_same_in_one_or_two_processes(self) -> None:
        items = [nested(depth) for depth in range(290, 345, 2)]
        with linux_with_cores(2):
            alone = forked.forked_map(unparsed, items, "1")
            shared = forked.forked_map(unparsed, items, "2")
        self.assertEqual(alone, shared)


class KeptWalksTest(unittest.TestCase):
    def test_walks_and_children_come_in_the_standard_order(self) -> None:
        tree = ast.parse(TREE)
        standard = walked_and_children(tree)
        with kept.kept_walks():
            first, again = walked_and_children(tree), walked_and_children(tree)
        self.assertEqual((first, again), (standard, standard))

    def test_a_changed_copy_is_walked_as_it_is_now(self) -> None:
        tree = ast.parse(TREE)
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

    def test_a_walk_that_failed_part_way_is_not_kept(self) -> None:
        tree = ast.parse(TREE)
        total = len(list(ast.walk(tree)))
        plain = ast.iter_child_nodes
        failing = mock.patch(
            "ast.iter_child_nodes", side_effect=[plain(tree), RecursionError]
        )
        with failing as children, kept.kept_walks():
            with self.assertRaises(RecursionError):
                list(ast.walk(tree))
            children.side_effect = plain
            self.assertEqual(len(list(ast.walk(tree))), total)

    def test_the_standard_functions_come_back_after_a_failure(self) -> None:
        standard = (ast.walk, ast.iter_child_nodes)
        with self.assertRaises(ValueError), kept.kept_walks():
            raise ValueError("stop")
        self.assertEqual((ast.walk, ast.iter_child_nodes), standard)


if __name__ == "__main__":
    unittest.main()
