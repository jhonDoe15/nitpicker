import json
import os
import re
import sys
import time

import pytest
import pytest_console

MARKS_PROPERTY = "nitpicker_marks"
OUTCOMES = {"passed", "failed", "skipped"}
REPEATED_PHASES = {"setup", "call"}
RETRIED = (
    "Passed only on a later attempt, so it counts as failed: a retry (a flaky mark, a retry plugin or "
    "a retry decorator) hides a flaky or racy test. Remove the retry and fix the cause."
)


def covered_seconds(intervals):
    total, reach = 0.0, None
    for started, ended in sorted(intervals):
        start = started if reach is None else max(started, reach)
        total += max(0.0, ended - start)
        reach = ended if reach is None else max(reach, ended)
    return total


class FunctionSetupTimes:
    def __init__(self):
        self.current = None
        self.charged = {}
        self.shared = {}

    def record(self, spans, started):
        if self.current is not None:
            spans.setdefault(self.current, []).append((started, time.perf_counter()))

    @pytest.hookimpl(hookwrapper=True)
    def pytest_runtest_protocol(self, item, nextitem):
        self.current = item.nodeid
        yield
        self.current = None
        self.charged.pop(item.nodeid, None)
        self.shared.pop(item.nodeid, None)

    @pytest.hookimpl(hookwrapper=True)
    def pytest_fixture_setup(self, fixturedef, request):
        started = time.perf_counter()
        yield
        self.record(self.charged if fixturedef.scope == "function" else self.shared, started)

    @pytest.hookimpl(hookwrapper=True)
    def pytest_runtest_call(self, item):
        started = time.perf_counter()
        yield
        self.record(self.charged, started)

    @pytest.hookimpl(trylast=True)
    def pytest_collection_modifyitems(self, items):
        for item in items:
            names = sorted({mark.name for mark in item.iter_markers()})
            item.user_properties.append((MARKS_PROPERTY, " ".join(names)))

    def seconds(self, nodeid):
        shared = self.shared.get(nodeid, [])
        spans = self.charged.get(nodeid, []) + shared
        return covered_seconds(spans) - covered_seconds(shared)

    @pytest.hookimpl(hookwrapper=True)
    def pytest_runtest_makereport(self, item, call):
        outcome = yield
        if call.when == "call":
            outcome.get_result().duration = self.seconds(item.nodeid)


CONFIG_RETRIES = "NITPICKER_CONFIG_RETRIES"
RETRY_MARK = "flaky"


class SingleAttempt:
    def __init__(self):
        self.config_retries = os.environ.get(CONFIG_RETRIES) == "1"
        self.phases = {}
        self.retried = set()
        self.first_failure = {}

    def note(self, report):
        phases = self.phases.setdefault(report.nodeid, set())
        if report.when in REPEATED_PHASES and report.when in phases or report.outcome not in OUTCOMES:
            self.retried.add(report.nodeid)
        phases.add(report.when)
        if report.outcome not in OUTCOMES or report.failed:
            self.first_failure.setdefault(report.nodeid, str(report.longrepr or ""))

    @pytest.hookimpl(hookwrapper=True)
    def pytest_runtest_logreport(self, report):
        if type(report) is not pytest.TestReport:
            yield
            return
        if self.config_retries and RETRY_MARK not in report.keywords:
            yield
            return
        self.note(report)
        if report.nodeid in self.retried and report.when == "call" and report.passed:
            first = self.first_failure.get(report.nodeid, "")
            report.outcome = "failed"
            report.longrepr = f"{RETRIED}\n\nFirst failure:\n{first}" if first else RETRIED
        yield


DESELECTED_REPORT = "NITPICKER_DESELECTED_REPORT"
PARAMETERS = re.compile(r"(?<=.)\[.*\]$")


class DeselectedTests:
    def pytest_deselected(self, items):
        report = os.environ.get(DESELECTED_REPORT)
        if not report:
            return
        with open(report, "a", encoding="utf-8") as lines:
            for item in items:
                _, line, name = item.location
                entry = {
                    "file": os.path.realpath(str(item.path)),
                    "line": (line or 0) + 1,
                    "test": PARAMETERS.sub("", name),
                }
                lines.write(json.dumps(entry) + "\n")


def main(arguments):
    sys.path[0] = os.getcwd()
    return pytest.main(arguments, plugins=[FunctionSetupTimes(), SingleAttempt(), DeselectedTests(), pytest_console])


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
