import ast
import functools
import importlib
import json
import os
import re
import sys
import tokenize
from collections.abc import Sequence

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
MINIMUM_PYTHON = (3, 10)
SKIPPED_RULE = "rules-skipped"
CHECK_FAILED_RULE = "rules-check-failed"
ALLOWANCES_REPORT = "rules-allowances.json"
REGEXES_REPORT = "rules-regexes.json"
REGEX_SITE_RULE = "regex-pattern"
TOO_DEEP_RULE = "rules-too-deep"
GUARDED_PREFIXES = ("security.", "signatures.", "concurrency.")


SKIPPED_FOLDERS = {"fixtures", "test-support", "e2e", "__pycache__"}
CHECK_DEFINITION = re.compile(r"^def check\(", re.MULTILINE)


def defines_check(path):
    with open(path, encoding="utf-8") as handle:
        return CHECK_DEFINITION.search(handle.read()) is not None


def check_module_names():
    names = []
    for root, folders, files in os.walk(HERE):
        folders[:] = sorted(name for name in folders if name not in SKIPPED_FOLDERS)
        if root == HERE:
            continue
        for name in sorted(files):
            path = os.path.join(root, name)
            if name.endswith(".py") and defines_check(path):
                module = os.path.relpath(path, HERE)[: -len(".py")].replace(os.sep, ".")
                names.append(module.removesuffix(".__init__"))
    return names


def load_checks():
    sys.path.insert(0, HERE)
    return [importlib.import_module(name) for name in check_module_names()]


class FileContext:
    def __init__(self, path, text, tree, project):
        from checks.common import import_aliases, is_domain_path

        self.path = path
        self.text = text
        self.tree = tree
        self.project = project
        self.options = project.options
        self.aliases = import_aliases(tree, project, path)
        self.tests = path in project.test_files
        self.domain = is_domain_path(path, self.tests)
        self.parents = {
            id(child): parent
            for parent in ast.walk(tree)
            for child in ast.iter_child_nodes(parent)
        }


def parse_file(path):
    try:
        with tokenize.open(path) as handle:
            text = handle.read()
        return text, ast.parse(text)
    except (OSError, SyntaxError, UnicodeDecodeError, ValueError):
        return None


def too_deep(path, subject):
    return {"rule": TOO_DEEP_RULE, "path": path, "subject": subject, "line": 1}


def review_findings(project):
    from review.members.cycles import member_cycle_findings
    from review.project.enum_predicates import enum_predicate_findings
    from review.project.forwarding import forwarding_findings
    from review.project.index import ProjectIndex
    from review.project.unused_options import unused_option_findings

    options = project.options
    index = ProjectIndex(project)
    checks = {
        "forwarding-wrapper": lambda: forwarding_findings(index),
        "exhaustive-enum-predicate": lambda: enum_predicate_findings(index),
        "unused-option": lambda: unused_option_findings(index, options),
        "generated-member-cycle": lambda: member_cycle_findings(index),
    }
    found = []
    for name, run in checks.items():
        try:
            found.extend(run())
        except RecursionError:
            found.append(too_deep(".", name))
    return found


def is_guarded(module):
    return getattr(module, "GUARDED", False) or module.__name__.startswith(GUARDED_PREFIXES)


def check_failure(module, context, error):
    return {
        "rule": CHECK_FAILED_RULE,
        "path": context.path,
        "subject": getattr(module, "RULE", module.__name__),
        "line": 1,
        "error": f"{type(error).__name__}: {error}",
    }


def run_check(module, context, step="check"):
    run = getattr(module, step, None)
    if run is None:
        return [], []
    try:
        return run(context), []
    except RecursionError:
        raise
    except Exception as error:
        if not is_guarded(module):
            raise
        return [], [check_failure(module, context, error)]


class Results:
    def __init__(self, findings, allowances, support):
        self.findings = findings
        self.allowances = allowances
        self.support = support
        self.project = None


def file_results(context, modules):
    found, allowances, deep = [], [], False
    for module in modules:
        try:
            checked, failures = run_check(module, context)
            allowed, allowance_failures = run_check(module, context, "allowances")
        except RecursionError:
            deep = True
            continue
        found.extend(checked + failures + allowance_failures)
        allowances.extend(allowed)
    return found + ([too_deep(context.path, "file")] if deep else []), allowances


def build_project(paths, options, findings=None):
    from index.project import Project
    from index.siblings import link_siblings
    from walking.kept import each_file

    project = Project(options, paths)
    for path in each_file(paths):
        try:
            source = parse_file(path)
        except RecursionError:
            if findings is not None:
                findings.append(too_deep(path, "all"))
            continue
        if source is not None:
            project.add(FileContext(path, source[0], source[1], project))
    link_siblings(project)
    return project


def longest_of_each_kind(contexts: Sequence[FileContext]) -> frozenset[int]:
    by_length = sorted(range(len(contexts)), key=lambda index: len(contexts[index].text))
    return frozenset({contexts[index].tests: index for index in by_length}.values())


def check_all(paths, options, modules):
    from checks.comments import stub_findings
    from security.support import support_files
    from workers.forked import Sharing, built_to_stay, forked_map

    findings = [item for path in paths for item in stub_findings(path)]
    project = built_to_stay()(build_project)(paths, options, findings)
    allowances = []
    contexts = list(project.contexts.values())
    sharing = Sharing(options.get("workerLimit"), longest_of_each_kind(contexts))
    for found, allowed in forked_map(
        functools.partial(file_results, modules=modules), contexts, sharing
    ):
        findings.extend(found)
        allowances.extend(allowed)
    support = project.memo("security-support-files", support_files)
    results = Results(findings + review_findings(project), allowances, sorted(support))
    results.project = project
    return results


def read_options(arguments):
    if len(arguments) < 3:
        return {}
    with open(arguments[2], encoding="utf-8") as handle:
        return json.load(handle)


def write_json(path, value):
    with open(path, "w", encoding="utf-8") as handle:
        json.dump(value, handle)


def skipped(out_file):
    version = ".".join(str(part) for part in sys.version_info[:3])
    write_json(
        out_file, [{"rule": SKIPPED_RULE, "path": ".", "subject": version, "line": 1}]
    )


def write_design_report(results, options, out_file):
    if "designFiles" in options:
        from design.report import write_design

        write_design(results.project, options, os.path.dirname(out_file))


def main(arguments):
    list_file, out_file = arguments[:2]
    if sys.version_info < MINIMUM_PYTHON:
        skipped(out_file)
        return
    options = read_options(arguments)
    options["workerLimit"] = os.environ.get("NITPICKER_MAX_PARALLEL")
    with open(list_file, encoding="utf-8") as handle:
        paths_to_check = [line.strip() for line in handle if line.strip()]
    results = check_all(paths_to_check, options, load_checks())
    write_reports(results, options, out_file)


def write_reports(results, options, out_file):
    results.findings.sort(
        key=lambda item: (item["path"], item["line"], item["rule"], item["subject"])
    )
    reported = [
        {k: v for k, v in item.items() if k not in {"end", "at"}}
        for item in results.findings
    ]
    write_json(out_file, [item for item in reported if item["rule"] != REGEX_SITE_RULE])
    regexes = [item for item in reported if item["rule"] == REGEX_SITE_RULE]
    write_json(os.path.join(os.path.dirname(out_file), REGEXES_REPORT), regexes)
    allowed = sorted(
        results.allowances, key=lambda item: (item["path"], item["line"], item["rule"])
    )
    allowances = {"supportFiles": results.support, "allowed": allowed}
    write_json(os.path.join(os.path.dirname(out_file), ALLOWANCES_REPORT), allowances)
    write_design_report(results, options, out_file)


if __name__ == "__main__":
    main(sys.argv[1:])
