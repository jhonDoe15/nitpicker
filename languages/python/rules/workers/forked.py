import ctypes
import multiprocessing
import os
import signal
import sys
from collections.abc import Callable, Sequence
from concurrent.futures import ProcessPoolExecutor
from contextvars import ContextVar
from typing import TypeVar

from walking.kept import kept_walks

DEFAULT_WORKERS = 2
PARENT_DEATH_SIGNAL = 1

Item = TypeVar("Item")
Checked = tuple[list[object], list[object]]

TASK: ContextVar[Callable[[int], Checked]] = ContextVar("task")


def worker_count(items: int, limit: str | None) -> int:
    if sys.platform != "linux":
        return 1
    cores = len(os.sched_getaffinity(0))
    wanted = DEFAULT_WORKERS if limit is None else int(limit)
    return max(1, min(wanted, cores, items))


def start_worker(task: Callable[[int], Checked]) -> None:
    ctypes.CDLL(None).prctl(PARENT_DEATH_SIGNAL, signal.SIGKILL)
    TASK.set(task)


def run_one(index: int) -> Checked:
    return TASK.get()(index)


def forked_map(
    work: Callable[[Item], Checked], items: Sequence[Item], limit: str | None
) -> list[Checked]:
    def task(index: int) -> Checked:
        with kept_walks():
            return work(items[index])

    indexes = range(len(items))
    workers = worker_count(len(items), limit)
    if workers == 1:
        return [task(index) for index in indexes]
    with ProcessPoolExecutor(
        workers,
        mp_context=multiprocessing.get_context("fork"),
        initializer=start_worker,
        initargs=(task,),
    ) as pool:
        return list(pool.map(run_one, indexes))
