import ctypes
import gc
import multiprocessing
import os
import re
import signal
import sys
import traceback
from collections.abc import Callable, Iterator, Sequence
from concurrent.futures import ProcessPoolExecutor
from contextlib import contextmanager
from contextvars import ContextVar
from dataclasses import dataclass
from typing import TypeVar

from walking.kept import kept_walks

DEFAULT_WORKERS = 2
WORKERS_ON_MANY_CORES = 3
MANY_CORES = 4
PARENT_DEATH_SIGNAL = 1
FRAMES_ABOVE_A_CHECK = 3
WHOLE_NUMBER = re.compile(r"\s*\d+(\.0*)?\s*")

Item = TypeVar("Item")
Checked = tuple[list[object], list[object]]

TASK: ContextVar[Callable[[int], Checked]] = ContextVar("task")


def wanted_workers(limit: str | None, cores: int) -> int:
    if limit is None or WHOLE_NUMBER.fullmatch(limit) is None:
        return WORKERS_ON_MANY_CORES if cores >= MANY_CORES else DEFAULT_WORKERS
    return int(float(limit))


def worker_count(items: int, limit: str | None) -> int:
    if sys.platform != "linux":
        return 1
    cores = len(os.sched_getaffinity(0))
    return max(1, min(wanted_workers(limit, cores), cores, items))


@contextmanager
def the_same_depth_in_every_process() -> Iterator[None]:
    before = sys.getrecursionlimit()
    depth = sum(1 for _ in traceback.walk_stack(None))
    sys.setrecursionlimit(before + depth - FRAMES_ABOVE_A_CHECK)
    try:
        yield
    finally:
        sys.setrecursionlimit(before)


@contextmanager
def built_to_stay() -> Iterator[None]:
    gc.disable()
    try:
        yield
    finally:
        gc.freeze()
        gc.enable()


def start_worker(task: Callable[[int], Checked], parent: int) -> None:
    ctypes.CDLL(None).prctl(PARENT_DEATH_SIGNAL, signal.SIGKILL)
    if os.getppid() != parent:
        os._exit(1)
    TASK.set(task)


def run_one(index: int) -> Checked:
    return TASK.get()(index)


def started_pool(
    workers: int, task: Callable[[int], Checked]
) -> ProcessPoolExecutor | OSError | NotImplementedError:
    try:
        return ProcessPoolExecutor(
            workers,
            mp_context=multiprocessing.get_context("fork"),
            initializer=start_worker,
            initargs=(task, os.getpid()),
        )
    except (OSError, NotImplementedError) as error:
        return error


@dataclass(frozen=True)
class Sharing:
    limit: str | None
    before_forking: frozenset[int] = frozenset()


def map_in_workers(
    task: Callable[[int], Checked], indexes: Sequence[int], workers: int
) -> list[Checked]:
    gc.freeze()
    pool = None if len(indexes) < 2 else started_pool(min(workers, len(indexes)), task)
    if pool is None or isinstance(pool, Exception):
        return [task(index) for index in indexes]
    with pool:
        return list(pool.map(run_one, indexes))


def forked_map(
    work: Callable[[Item], Checked], items: Sequence[Item], sharing: Sharing
) -> list[Checked]:
    def task(index: int) -> Checked:
        with the_same_depth_in_every_process(), kept_walks():
            return work(items[index])

    indexes = range(len(items))
    workers = worker_count(len(items), sharing.limit)
    if workers == 1:
        return [task(index) for index in indexes]
    checked = {index: task(index) for index in sorted(sharing.before_forking)}
    rest = [index for index in indexes if index not in checked]
    checked.update(zip(rest, map_in_workers(task, rest, workers)))
    return [checked[index] for index in indexes]
