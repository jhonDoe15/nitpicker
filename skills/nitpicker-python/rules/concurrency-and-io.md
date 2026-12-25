# Async code, logging, time, processes and secrets

Part of the [nitpicker-python](../SKILL.md) skill. Write these forms from the start; the gate is a backstop.

- Fan-out: bound concurrent remote or message calls. Hold an `asyncio.Semaphore` (or `anyio.CapacityLimiter`) around each call, or `gather` fixed-size chunks. Never `asyncio.gather(*(fetch(u) for u in urls))` over a runtime collection.
- Per-item I/O: fetch or write a loop's items in one batch call (`WHERE id IN (...)`, `bulk_create`, `executemany`) or in fixed-size chunks. `asyncio.gather`, a task group's `start_soon`, `asyncio.to_thread` or `run_in_executor` over one database query per item is still one query per item (`io-in-loop`).
- Accumulators: `append`, `extend` or `update` one list or dict in the loop, or build it with a comprehension or `itertools.chain.from_iterable`; never rebuild it from a copy of itself (`acc = acc + [x]`, `[*acc, x]`, `{**acc, k: v}`) on every pass (`accumulator-copy`). A copy per pass is right when each one is kept (`frames.append((*path, node))`).
- Relationships: load what a loop reads in the query that fetches the rows (`select_related` or `prefetch_related` in Django, `selectinload` or `joinedload` in SQLAlchemy); never read a lazy relationship on each row (`lazy-relation-in-loop`).
- GraphQL resolvers: a Strawberry field or Graphene `resolve_*` method of a type returned as a list runs once per parent, so batch its lookup with a `DataLoader` (`info.context.customer_loader.load(self.customer_id)`) instead of querying in it (`resolver-query-per-parent`).
- Cache writes wait for the commit: `transaction.on_commit(lambda: cache.delete(key))` (Django) or after the `session.begin()` block, never `cache.set`/`delete` or a dict filled with a new row inside it (`cache-write-in-transaction`).
- Remote calls: none inside a transaction or while a lock is held (`remote-call-in-transaction`, `remote-call-under-lock`); call before the transaction or after the commit (`transaction.on_commit`), copy what you need out of the lock first, or record an outbox row and send it from a worker.
- Retried writes: a write inside a retry (`@retry`, a `Retrying` loop, a Celery task with `autoretry_for`) carries a stable key: an idempotency key for a payment, a deduplication or message id for a message (`task_id=` for Celery), an upsert for an insert; or retry only the read (`retry-without-idempotency`).
- A database write and a message publish do not share a function: write an outbox row in the same transaction and let a relay publish it and mark that row sent (`dual-write-without-outbox`).
- Related writes share one transaction (`with session.begin():`, `with transaction.atomic():`), written through the session the block opened; a check that decides a create is atomic (`get_or_create`, `ON CONFLICT`) or locks the row (`select_for_update()`, `with_for_update()`) (`related-writes-without-transaction`, `write-outside-transaction`, `check-then-write-race`).
- Scheduled and queued jobs (Celery tasks, APScheduler jobs, Django management commands) isolate each item of a loop that does I/O: a `try`/`except` per item that records the failure, or one task per item with `.delay(item)` (`job-item-failure-stops-run`).
- Reads of a model with a soft-delete or visibility column apply the filter the project's other reads use (`deleted_at__isnull=True`, `.alive()`, a filtering default manager, SQLAlchemy `with_loader_criteria`); trash, restore, purge and admin code reads deleted rows on purpose; the same holds for an activity flag (`active=True`, `internal=False`, `user__is_active=True`) and a scoping method such as `.restrict(request.user, "view")` that most reads of the model apply (`soft-delete-filter-missing`).
- Loops and lookups over a collection of items with a deleted or hidden flag skip flagged items the way the project's other code does (a guard on the flag, a helper such as `live(items)`, a narrowed type); undo, restore and sync code reads them on purpose (`deleted-item-filter-missing`).
- Route handlers declare the auth requirement the project's other handlers use: the same `Depends(get_current_user)` or `Security(...)` in FastAPI (or on the router), `permission_classes` in Django REST framework, the login decorator in Flask; public routes (login, health, webhooks) are the exception (`route-without-auth`).
- A Django receiver that clears a cache on `post_save` is also connected to `post_delete` (stack both `@receiver` decorators, or add a second receiver that clears the same keys; `m2m_changed` for many-to-many data), and its module is imported from `AppConfig.ready()` (`cache-invalidated-on-save-only`, `signal-receiver-never-connected`).
- In a project with several databases, a function that receives an alias (`using`, `db_alias`, a signal receiver's `using`, a migration's `schema_editor.connection.alias`) passes it on: `Model.objects.using(using)`, `instance.save(using=using)`, `transaction.atomic(using=using)` (`database-alias-not-passed`).
- Django permission names carry the app label: `user.has_perm("shop.change_order")`, `@permission_required("shop.view_order")`, never a bare codename that matches no user (`permission-name-without-app-label`).
- Build a pydantic `TypeAdapter`, a jinja2 `Environment` or a `fastjsonschema.compile` validator once, at module level or in `__init__`, not inside a function that runs per call (`reusable-object-per-call`).
- Trio, AnyIO and `asyncio.TaskGroup`: open a resource around the whole task group or inside the
  child task, never in a `with` inside the group that hands it to `start_soon`/`create_task`
  (`task-outlives-resource`). In Trio and AnyIO, an `await` in `finally:` or a cancellation handler
  needs `with trio.CancelScope(deadline=trio.current_time() + 5, shield=True):` around it (`unshielded-cleanup-await`).
- A `close`, `aclose`, `__exit__`, `__aexit__` or fixture teardown that releases several resources registers them on
  `contextlib.ExitStack` / `AsyncExitStack` (or `gather(..., return_exceptions=True)`, or `try`/`finally`), never
  `await a.aclose()` then `await b.aclose()` (`cleanup-skipped-on-failure`).
- A `@contextmanager` (or a set, call, reset sequence) puts the undo step in `finally:` after the `yield`:
  `token = var.set(x)`, `try: yield`, `finally: var.reset(token)` (`reset-skipped-on-failure`).
- A `close` that clears a dict of futures kept for pending requests fails every one first
  (`future.set_exception(ConnectionError("closed"))` or `future.cancel()`), so no awaiting caller hangs
  (`pending-unsettled-on-close`).
- A class with a `close` keeps the handle of every `loop.call_later`, `call_at` or `threading.Timer` and cancels it
  there, and removes its `add_signal_handler` registrations (`handle-unreleased-on-close`).
- A task or future kept on an attribute and awaited on later calls is cleared in an `except` only while it still
  is this attempt (`if self._connection is attempt: self._connection = None`); never `functools.cache` on an
  `async def` (`cached-rejection`).
- A dict, set or list attribute that a method adds per request or session to is popped, deleted or cleared when that
  ends, bounded with a `len` check or a `deque(maxlen=...)` (`unbounded-collection`).
- Timeouts: every path through a `trio.fail_after`, `move_on_after`, `anyio.fail_after`,
  `asyncio.timeout` or `CancelScope(deadline=...)` block must reach a checkpoint. A branch that runs
  blocking or CPU work without an `await` cannot be interrupted: `await asyncio.to_thread(work)`
  (`trio.to_thread.run_sync`) or add `await asyncio.sleep(0)` first
  (`timeout-scope-path-without-checkpoint`).
- Async: inside `async def`, `await asyncio.sleep(...)`, an async client (`httpx.AsyncClient`),
  `asyncio.create_subprocess_exec`, and `await asyncio.to_thread(...)` for other blocking calls. No
  `timeout` parameter: the caller wraps the call in `async with asyncio.timeout(...)`, and the scope
  holds an `await`. Wait on an `asyncio.Event`, not a sleep loop.
- A public function does not sleep a module constant it cannot override (`uninjectable-delay`):
  `time.sleep(RETRY_DELAY)` or `asyncio.sleep(RETRY_DELAY)` makes a test wait it out. Take
  `delay=RETRY_DELAY` as a parameter (or a constructor argument kept in a field).
- Output: the project's logger (`logging.getLogger(__name__)`, structlog or loguru) for diagnostics,
  never bare `print`; a `domain` package returns a result instead and leaves logging to `adapters/`.
  A program's own output (what a command prints) goes through a `TextIO` parameter: `out.write(...)`
  or `print(..., file=out)`. Only the entry point (`main.py`, `cli.py`, a `[project.scripts]` target
  or the `if __name__ == "__main__":` block) names `sys.stdout` / `sys.stderr` and passes it in
  (`process-stream-access`). A log in an `except` keeps the traceback (`logger.exception(...)` or
  `exc_info=True`); passing the error as an argument or `str(error)` drops it. Logging alone is not
  handling: also re-raise the error or return a failure that carries it.
- Loggers: `logging.getLogger(__name__)`, never `logging.Logger(...)` or the root `logging.info(...)`;
  `logger.exception(...)` only inside an `except`, `logging.WARNING` rather than `WARN`.
- Time: aware datetimes only: `datetime(2026, 1, 1, tzinfo=timezone.utc)`,
  `datetime.now(tz=timezone.utc)`, `datetime.fromtimestamp(value, tz=timezone.utc)`. Parse with
  `%z`, `.replace(tzinfo=...)` for a known zone, or `date.fromisoformat(text)` for a date-only
  string. A date is `datetime.now(tz=zone).date()` in the zone it is meant in, not `date.today()`.
  Domain code takes the clock as a parameter; tests pass a fixed aware datetime or freeze the time.
- Let the database count, filter, sort and aggregate: `.count()`/`.exists()` instead of `len()` or a
  truth test on a queryset or `.all()` list, `.filter()`/`.where()` instead of a comprehension with an
  `if`, `any()` or `next()`, `.order_by()` instead of `sorted()`, and `.aggregate()`/`func.sum` instead
  of `sum()`, `max()` or `Counter` over the rows (`in-memory-query`).
- Let the database change rows too: `Model.objects.filter(...).update(status="expired")` or `session.execute(update(Model).where(...).values(...))` instead of loading rows, assigning the same value to each and calling `bulk_update` or `commit` (`in-memory-update`).
- Give a model that the code loads, changes and saves again a version column (`unversioned-orm-entity`): `version: Mapped[int] = mapped_column(default=1)` and `__mapper_args__ = {"version_id_col": version}`, so a stale commit raises `StaleDataError` instead of overwriting the other write. Django models are not reported.
- Ask for what you use: `values_list("email", flat=True)` or `select(User.email)` instead of loading whole rows to read one column (`row-for-one-column`), and `.exists()` or `select(exists().where(...))` instead of `.count() > 0` or `.first() is not None` (`row-for-existence`).
- Optimistic-lock retries: retry a `StaleDataError` by reading the row again inside each attempt (`order = session.get(Order, order_id)`, apply the change, `commit()`), never by committing the object loaded before the retry (`stale-retry`).
- Index every foreign key in the migration that adds it (Alembic `op.create_index`, or `index=True` on
  the column), with an index or primary key that starts with the column. PostgreSQL does not create one
  (`foreign-key-index`).
- Give every field written from a request a validation bound at or below its column width
  (`Field(max_length=30)` for `String(30)`), and keep the OpenAPI `maxLength`, `minLength` and `pattern` equal to
  the validation of the same property (`field-limit-mismatch`). A column wider than the validation is fine.
- Join at most one collection into a query: `joinedload(Order.lines)` next to to-one relations, and
  `selectinload(Order.payments)` for the other collections (`multiple-collection-joins`).
- Index every foreign key: `index=True` on a SQLAlchemy `mapped_column(ForeignKey(...))` or SQLModel
  `Field(foreign_key=...)`, or an `Index` that starts with the column; never `db_index=False` on a Django
  `ForeignKey` without a `Meta.indexes` entry that starts with it (`unindexed-foreign-key`).
- Debugging and processes: remove debugger imports and breakpoints before committing. Pass
  `check=True` to `subprocess.run`, or `check=False` and handle `returncode`.
- A future that a callback completes also gets a failure path: `register(reply.set_result, reply.set_exception)`,
  or an `except` in the callback that calls `set_exception`; better, await `loop.run_in_executor(...)` or
  `asyncio.to_thread(...)`, which raise by themselves (`future-without-exception`).
- Child processes: give every wait a deadline: `subprocess.run(args, timeout=30, check=True)`,
  `process.communicate(timeout=30)`, and asyncio process waits inside `async with asyncio.timeout(30):`
  (`subprocess-without-timeout`; a build wrapper that only runs a child to completion takes an exception).
  Never pass a project-sized file listing or classpath on the command line (pass `@args.txt`, stdin,
  `--files-from`, `CLASSPATH` or chunks: `growing-process-arguments`); guard filtered/discovered lists with
  `if not items:` before passing them as an option value (`unguarded-option-list`); handle `None` from
  `Popen.poll()` or an unwaited `proc.returncode` instead of treating `None` as exit 0 (`status-only-spawn-check`);
  decide failure from `returncode != 0`, not non-empty `stderr` (`stderr-as-failure`); keep the tail (`stderr[-4000:]`)
  or head and tail instead of slicing error output from the front (`head-cut-error-output`); and when setting a
  timeout on a shell or launcher, invoke the tool directly or run `Popen(..., start_new_session=True)` and kill the
  process group with `os.killpg` on `TimeoutExpired` (`wrapper-only-timeout`).
- Repeated work: hoist constant URL, registry, module, timezone or selector lookups out of loops
  (`constant-lookup-in-loop`); in an ancestor-climbing loop, narrow the level kind or cache per node before searching
  its subtree (`subtree-search-per-ancestor`); bind a tested call (`if (result := resolve(x)):`) and memoize repeated
  recursive calls (`repeated-call`); move pure collection/sorting work below an early exit that does not use it
  (`work-before-early-exit`); and stream or process files one input at a time instead of reading every file into a
  list before a single pass (`read-all-before-pass`).
- Blocking helpers stay out of `async def`: `await asyncio.to_thread(fetch_profile, url)` or
  `loop.run_in_executor(None, fetch_profile, url)` for a plain function that calls `requests`, `httpx.get`,
  `time.sleep` or `subprocess.run`, or an async client (`blocking-helper-in-async`; startup work takes an exception).
  The same holds for Django ORM queries (`await sync_to_async(load)(id)` or `aget`, `acount`, `async for`),
  `ssl.create_default_context(cafile=...)`, `Path.read_text`, thread and file locks and a hook's `get_connection`;
  use `asyncio.get_running_loop()`, never `get_event_loop()`, in a coroutine.
- Waits for a worker have a deadline: `future.result(timeout=30)`, `concurrent.futures.wait(futures, timeout=30)`,
  `thread.join(timeout=30)` and then `thread.is_alive()`; never the no-argument form
  (`unbounded-wait`; a shutdown that joins the worker it just stopped takes an exception).
- Pages of rows: a query that takes a page (`limit`, `offset`, a queryset slice, SQL `LIMIT`) or builds an
  `array_agg`/`json_agg` list orders on a unique key: `select(User).order_by(User.created.desc(), User.id).limit(20)`,
  `Order.objects.order_by("-created", "id")[:20]`, `func.array_agg(aggregate_order_by(...))` (`unordered-query`).
- A list in `in_(...)` or `insert(...).values(rows)` has an empty check first and goes in fixed-size chunks
  (`for part in itertools.batched(ids, 1000):`), or goes as one array parameter; insert many rows with
  `session.execute(insert(User), rows)` (`unbounded-query-array`).
- Time units: name a time value with its unit (`timeout_ms`, `ttl_seconds`) and let it meet only the same
  unit: convert once where it enters (`ttl_seconds * 1000`, `time.time()` for JWT `exp`), pass seconds to
  `time.sleep` and `datetime.fromtimestamp`, and keep epoch times in an `int` or a `datetime`, never a
  32-bit `numpy.int32` (`time-unit-mismatch`).
- PostgreSQL connections get a statement timeout once, where they are made:
  `psycopg.connect(dsn, options="-c statement_timeout=30000")`, `asyncpg.create_pool(dsn, command_timeout=30)`,
  `create_engine(url, connect_args={"options": "-c statement_timeout=30000"})`, Django
  `"OPTIONS": {"options": "-c statement_timeout=30000"}` (`client-without-timeout`).
- Test an environment variable for a value, not for `None`: `if not os.environ.get("API_URL"):` and
  `os.environ.get("PORT") or "8000"`, never `is not None`, `in os.environ` or a `getenv` default; `API_URL=`
  gives `""`, which those count as set (`env-none-only-check`).
- Build engines, pools, clients and apps in the composition root only (`managed-resource-outside-composition-root`):
  `create_engine`, `asyncpg.create_pool`, `redis.Redis`, `httpx.Client`, `requests.Session`, `aiohttp.ClientSession`,
  `boto3.client` and `Celery(...)` go in `main.py`, `server.py` or `composition_root.py`, and the feature code takes
  the object as a parameter. The root only wires (`branch-in-composition-root`): no `if`, loop, `match` or `or`
  default there; pick an implementation by configuration through a lookup table (`BACKENDS[settings.store]()`).
- Secrets: never put a secret in code (`password`, `token`, `api_key`, ... assigned a literal, also as the
  fallback of `os.getenv`); read it from the environment in the composition root. Never log, print,
  warn or raise with it: log that it is set (`token is not None`) or a masked tail.
