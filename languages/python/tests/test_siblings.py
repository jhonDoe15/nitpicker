import ast
import unittest
from types import SimpleNamespace

from tests import rules_path  # noqa: F401
from checks.common import import_aliases
from index.project import Project
from index.siblings import link_siblings


def project_of(files):
    project = Project({}, list(files))
    for path, source in files.items():
        tree = ast.parse(source)
        project.add(SimpleNamespace(path=path, tree=tree, aliases=import_aliases(tree, project, path)))
    link_siblings(project)
    return project


def found_from(project, importer, name="refuse"):
    return project.locate(project.contexts[importer].aliases[0][name])


class SiblingModules(unittest.TestCase):
    def test_a_script_finds_the_module_beside_it(self):
        project = project_of(
            {
                "fix/run.py": "from texts import refuse\n",
                "fix/deep/one.py": "from texts import refuse, LIMIT\n",
                "fix/texts.py": "LIMIT: int = 3\n\n\ndef refuse(): ...\n",
            }
        )
        self.assertEqual(found_from(project, "fix/run.py"), ("fix/texts.py", "refuse"))
        self.assertEqual(found_from(project, "fix/deep/one.py", "LIMIT"), ("fix/texts.py", "LIMIT"))

    def test_a_library_with_the_name_of_a_file_stays_a_library(self):
        project = project_of(
            {
                "adapters/cache.py": "from redis import Redis\n",
                "adapters/redis.py": "from redis import Redis\n\n\ndef connect(): ...\n",
            }
        )
        self.assertIsNone(found_from(project, "adapters/cache.py", "Redis"))

    def test_a_package_does_not_import_its_modules_by_bare_name(self):
        project = project_of(
            {
                "app/__init__.py": "",
                "app/run.py": "from texts import refuse\n",
                "app/texts.py": "def refuse(): ...\n",
            }
        )
        self.assertIsNone(found_from(project, "app/run.py"))

    def test_another_folder_does_not_see_the_module(self):
        project = project_of(
            {
                "fix/run.py": "from texts import refuse\n",
                "fix/texts.py": "def refuse(): ...\n",
                "other/app.py": "from texts import refuse\n",
            }
        )
        self.assertIsNone(found_from(project, "other/app.py"))

    def test_each_folder_finds_its_own_module(self):
        files = {}
        for folder in ("one", "two"):
            files[f"{folder}/run.py"] = "from texts import refuse\n"
            files[f"{folder}/texts.py"] = "def refuse(): ...\n"
        project = project_of(files)
        self.assertEqual(found_from(project, "one/run.py"), ("one/texts.py", "refuse"))
        self.assertEqual(found_from(project, "two/run.py"), ("two/texts.py", "refuse"))


if __name__ == "__main__":
    unittest.main()
