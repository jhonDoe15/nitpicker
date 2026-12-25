import importlib
import unittest
from unittest import mock

forked = importlib.import_module("rules.workers.forked")
Checked = tuple[list[object], list[object]]


def tripled(item: str) -> Checked:
    return [item * 3], []


def refused(item: str) -> Checked:
    return [int(item)], []


def worker_count_on_linux(items: int, cores: int = 8, limit: str | None = None) -> int:
    affinity = mock.patch("os.sched_getaffinity", create=True)
    with affinity as cores_of, mock.patch("sys.platform", "linux"):
        cores_of.return_value = range(cores)
        return forked.worker_count(items, limit)


class WorkerCountTest(unittest.TestCase):
    def test_two_workers_unless_the_run_sets_a_limit(self) -> None:
        limited = [
            worker_count_on_linux(100, limit=limit) for limit in (None, "1", "6")
        ]
        self.assertEqual(limited, [2, 1, 6])

    def test_never_more_than_the_cores_or_the_items(self) -> None:
        counts = [
            worker_count_on_linux(100, cores=1),
            worker_count_on_linux(1),
            worker_count_on_linux(0),
        ]
        self.assertEqual(counts, [1, 1, 1])

    def test_one_process_where_forking_is_not_safe(self) -> None:
        with mock.patch("sys.platform", "darwin"):
            self.assertEqual(forked.worker_count(100, None), 1)


class ForkedMapTest(unittest.TestCase):
    def test_results_keep_the_order_of_the_items_in_one_or_two_processes(self) -> None:
        items = [str(number) for number in range(20)]
        expected: list[Checked] = [([item * 3], []) for item in items]
        alone = forked.forked_map(tripled, items, "1")
        shared = forked.forked_map(tripled, items, "2")
        self.assertEqual([alone, shared], [expected, expected])

    def test_an_error_in_the_work_is_raised_to_the_caller(self) -> None:
        with self.assertRaises(ValueError):
            forked.forked_map(refused, ["1", "no", "2"], "2")


if __name__ == "__main__":
    unittest.main()
