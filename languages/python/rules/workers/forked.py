import ctypes
import multiprocessing
import os
import signal
import sys
from concurrent.futures import ProcessPoolExecutor

DEFAULT_WORKERS = 2
PARENT_DEATH_SIGNAL = 1

current_work: list = []


def worker_count(items):
    if sys.platform != "linux":
        return 1
    cores = len(os.sched_getaffinity(0))
    wanted = int(os.environ.get("NITPICKER_MAX_PARALLEL") or DEFAULT_WORKERS)
    return max(1, min(wanted, cores, items))


def end_with_parent():
    ctypes.CDLL(None).prctl(PARENT_DEATH_SIGNAL, signal.SIGKILL)


def run_one(item):
    return current_work[0](item)


def forked_map(work, items):
    workers = worker_count(len(items))
    if workers == 1:
        return [work(item) for item in items]
    current_work[:] = [work]
    context = multiprocessing.get_context("fork")
    try:
        with ProcessPoolExecutor(workers, mp_context=context, initializer=end_with_parent) as pool:
            return list(pool.map(run_one, items))
    finally:
        current_work.clear()
