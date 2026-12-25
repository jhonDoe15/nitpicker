import importlib
import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock


import_scan = importlib.import_module("adapters.import-scan")
nitpicker_rules = importlib.import_module("rules.nitpicker_rules")

FILES = {
    "shop/__init__.py": "from shop.tax import rate\n__all__ = ['rate', 1]\n",
    "shop/tax.py": "def rate():\n    return 7\n",
    "shop/broken.py": "def (:\n",
}


class Named:
    __name__ = "named"

    @staticmethod
    def check(context: object) -> list[dict[str, object]]:
        path = getattr(context, "path", "")
        return [{"rule": "named", "path": path, "subject": "file", "line": 1}]


def written(root: str) -> list[str]:
    for relative, text in FILES.items():
        target = Path(root) / relative
        target.parent.mkdir(exist_ok=True)
        target.write_text(text, encoding="utf-8")
    return [str(Path(root) / relative) for relative in FILES]


class ScanTest(unittest.TestCase):
    def test_reads_what_parses_and_names_what_a_package_exports(self) -> None:
        with tempfile.TemporaryDirectory() as root:
            written(root)
            scanned = import_scan.scan(root, list(FILES))
        package = scanned["shop/__init__.py"]
        exported = [item["names"] for item in package if item.get("exported")]
        read = ["shop/__init__.py", "shop/tax.py"]
        self.assertEqual((sorted(scanned), exported), (read, [["rate"]]))


class CheckAllTest(unittest.TestCase):
    def test_every_file_that_parses_is_checked_in_file_order(self) -> None:
        with tempfile.TemporaryDirectory() as root:
            paths = written(root)
            results = nitpicker_rules.check_all(paths, {}, [Named])
        found = results.findings
        checked = [item["path"] for item in found if item["rule"] == "named"]
        self.assertEqual(checked, paths[:2])


class MainTest(unittest.TestCase):
    def test_the_worker_limit_of_the_run_reaches_the_check_of_the_files(self) -> None:
        with tempfile.TemporaryDirectory() as root:
            listed = Path(root) / "files.txt"
            listed.write_text("\n".join(written(root)), encoding="utf-8")
            out = Path(root) / "rules.json"
            with mock.patch.dict(os.environ, {"NITPICKER_MAX_PARALLEL": "1"}):
                nitpicker_rules.main([str(listed), str(out)])
            found = json.loads(out.read_text(encoding="utf-8"))
        self.assertEqual([item["path"] for item in found if item["line"] == 0], [])


if __name__ == "__main__":
    unittest.main()
