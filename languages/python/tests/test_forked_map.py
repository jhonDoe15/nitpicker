import os
import unittest
from unittest import mock

from tests import rules_path  # noqa: F401
from workers import forked

LIMIT = "NITPICKER_MAX_PARALLEL"


def on_linux(cores):
    return (
        mock.patch.object(forked.sys, "platform", "linux"),
        mock.patch.object(forked.os, "sched_getaffinity", lambda _: set(range(cores)), create=True),
    )


class WorkerCountTest(unittest.TestCase):
    def count(self, items, cores=8, environment=None):
        platform, affinity = on_linux(cores)
        with platform, affinity, mock.patch.dict(os.environ, environment or {}, clear=True):
            return forked.worker_count(items)

    def test_two_workers_unless_the_run_sets_a_limit(self):
        self.assertEqual(self.count(100), 2)
        self.assertEqual(self.count(100, environment={LIMIT: "1"}), 1)
        self.assertEqual(self.count(100, environment={LIMIT: "6"}), 6)

    def test_never_more_than_the_cores_or_the_items(self):
        self.assertEqual(self.count(100, cores=1), 1)
        self.assertEqual(self.count(1), 1)
        self.assertEqual(self.count(0), 1)

    def test_one_process_where_forking_is_not_safe(self):
        with mock.patch.object(forked.sys, "platform", "darwin"):
            self.assertEqual(forked.worker_count(100), 1)


class ForkedMapTest(unittest.TestCase):
    def test_results_keep_the_order_of_the_items(self):
        shared = {"factor": 3}
        for limit in ("1", "2"):
            with mock.patch.dict(os.environ, {LIMIT: limit}):
                self.assertEqual(
                    forked.forked_map(lambda item: item * shared["factor"], list(range(20))),
                    list(range(0, 60, 3)),
                )

    def test_an_error_in_the_work_is_raised_to_the_caller(self):
        with mock.patch.dict(os.environ, {LIMIT: "2"}), self.assertRaises(ZeroDivisionError):
            forked.forked_map(lambda item: 1 // item, [1, 0, 2])


if __name__ == "__main__":
    unittest.main()
