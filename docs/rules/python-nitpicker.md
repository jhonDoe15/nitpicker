# Python: nitpicker rules

The Python rules nitpicker's own script checks (`python-rules/*`), the coupling and import-cycle findings, the ruff format check and the finding for a run in which no tests ran. This page lists 223 rules. [All pages](README.md).

The guide for these rules: [docs/python-preset.md](../python-preset.md).

Unless an entry says otherwise:

- **Presets:** Python
- **Analyzers:** `python`
- **Why it is on:** One of the checks of nitpicker's own Python script. It runs on the Python source and tests and names one allowed form.
- **Fix:** None: fix it by hand.

<a id="coupling-no-import-outside-roots"></a>

### `coupling/no-import-outside-roots`

Production code imports a project module outside `python.sourceRoots`.

- **Labels:** maintainability
- **Why it is on:** Code outside the source roots is not checked by the gate, so production code must not depend on it.
- **Allowed form:** Move the imported code under a source root, or add its folder to `python.sourceRoots` so the gate checks it.
- **Exception:** It has no exception: set `python.sourceRoots`.

<a id="coupling-no-production-cycles"></a>

### `coupling/no-production-cycles`

A module that is in an import cycle with other modules of its package.

- **Labels:** maintainability
- **Why it is on:** A cycle makes modules impossible to load, test or replace one at a time.
- **Allowed form:** Move what they share into a module both import, or pass it in instead of importing it back.
- **Exception:** If this is intended, add `{"rule":"no-production-cycles","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-accumulator-copy"></a>

### `python-rules/accumulator-copy`

`<name>` is replaced by a copy of itself (``) on every pass of the loop, so the work grows with the square of the list.

- **Labels:** performance
- **Allowed form:** Append to one list in the loop (`acc.append(item)`, `acc.extend(items)`), build it with a comprehension or `itertools.chain.from_iterable`, or fill one dict or `collections.defaultdict` in the loop (`acc[key] = value`, `acc.update(pairs)`). The unpacked form `[*acc, item]` that ruff suggests for `acc + [item]` is a copy too.
- **Exception:** If this is intended, add `{"rule":"accumulator-copy","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-any-in-domain"></a>

### `python-rules/any-in-domain`

`<name>` uses `Any` in domain code.

- **Labels:** maintainability
- **Allowed form:** Use the real type, a `Protocol`, a `TypeVar` or a frozen dataclass; parse untrusted data at the boundary so the domain only sees typed values.
- **Exception:** If this is intended, add `{"rule":"any-in-domain","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-assert-on-external-state"></a>

### `python-rules/assert-on-external-state`

`assert <name>` checks a value that comes from outside this function (the nullable field ``): when it is missing the request or job crashes with an `AssertionError` instead of handling it, and `python -O` removes the check.

- **Labels:** bug, reliability
- **Allowed form:** Handle the missing value: `if schedule is None: return None`, or raise a domain error (`raise NotFound(...)`, `raise HTTPException(404)`), or use the value only when present (`schedule.name if schedule else None`). Keep `assert` for a value this function just built.
- **Exception:** If this is intended, add `{"rule":"assert-on-external-state","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-async-twin-drift"></a>

### `python-rules/async-twin-drift`

`<name>` and `<sync twin>` are twins, but only the async one \<difference>: `<sync twin>` does not, so sync and async callers get different results.

- **Labels:** maintainability, async
- **Allowed form:** Give both twins the same parameters, guards, caught exception types and calls, or move the shared behaviour into one function that both call (a sync helper for the logic, the async twin only awaiting the I/O). An exception fits only when the difference is intended and documented, such as an executor offload.
- **Exception:** If this is intended, add `{"rule":"async-twin-drift","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-atomic-update-across-await"></a>

### `python-rules/atomic-update-across-await`

`<name>` is updated from a value read before an `await`: another task can change it while this one is suspended, and the write then overwrites that change.

- **Labels:** bug, async
- **Allowed form:** Await the new value into a local first and read and write the shared state in one step with no `await` between them (`delta = await fetch()` then `self.total += delta`), or serialize the whole update with one lock that every task shares (`self.lock = asyncio.Lock()` in `__init__`, then `async with self.lock:`); a lock or semaphore built in the method, a semaphore of more than one slot and a lock passed in are not proof.
- **Exception:** If this is intended, add `{"rule":"atomic-update-across-await","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-blind-suppress"></a>

### `python-rules/blind-suppress`

`<name>` ignores every error.

- **Labels:** reliability
- **Allowed form:** Name the expected exception: `contextlib.suppress(KeyError)`; or handle it or re-raise it with its cause. In a test, use `pytest.raises(SpecificError)` (`self.assertRaises` in unittest).
- **Exception:** If this is intended, add `{"rule":"blind-suppress","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-blocking-helper-in-async"></a>

### `python-rules/blocking-helper-in-async`

`<name>` runs in this async function and blocks the event loop while it waits for the database, a file or a lock, which stalls every other task.

- **Labels:** performance, async
- **Allowed form:** Run the blocking work in a worker thread: `await asyncio.to_thread(fetch_profile, url)`, `await loop.run_in_executor(None, fetch_profile, url)` or, for Django ORM code, `await sync_to_async(load_credits)(team_id)` or the async methods (`await Model.objects.aget(...)`, `acount`, `acreate`, `async for`); use `asyncio.get_running_loop()` instead of `get_event_loop()`, and an async client (`httpx.AsyncClient`, `aiohttp`) with `await asyncio.sleep(...)`. Work done at startup, before the loop serves requests, takes an exception.
- **Exception:** If this is intended, add `{"rule":"blocking-helper-in-async","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-boolean-flag-parameter"></a>

### `python-rules/boolean-flag-parameter`

`<name>` switches a public function between two behaviors.

- **Labels:** maintainability
- **Allowed form:** Make the flag keyword-only, `def send(message, *, urgent=False)`, split the function into two named for each behavior, or pass an enum. click, typer and FastAPI pass options by keyword, so `def command(*, verbose: bool)` works there. A method that overrides a base class takes `@typing.override` (`typing_extensions.override` before Python 3.12), which lifts the rule.
- **Exception:** If this is intended, add `{"rule":"boolean-flag-parameter","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-branch-in-composition-root"></a>

### `python-rules/branch-in-composition-root`

The composition root contains \<name>, but it should only wire features together.

- **Labels:** maintainability
- **Allowed form:** The composition root only wires: it builds the objects and passes them in. Move the decision into the feature (a factory in its own module), or choose the implementation by configuration through a lookup table (`BACKENDS = {"memory": MemoryStore, "redis": RedisStore}` then `BACKENDS[settings.store]()`). `if __name__ == "__main__":`, `if TYPE_CHECKING:` and a guard that only raises (`if url is None: raise RuntimeError("DATABASE_URL is missing")`) may stay. An exception fits only when this branch belongs here.
- **Exception:** If this is intended, add `{"rule":"branch-in-composition-root","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-branch-in-composition-root`](typescript-nitpicker.md#eslint-nitpicker-no-branch-in-composition-root)

<a id="python-rules-cache-invalidated-on-save-only"></a>

### `python-rules/cache-invalidated-on-save-only`

`<name>` clears the cache (`the cache`) on `post_save` of `<model>`, but no `post_delete` receiver of `<model>` clears it: deleting a row leaves its stale entries, so a removed \<model> keeps applying until they expire.

- **Labels:** bug, persistence
- **Allowed form:** Connect the same function to the delete signal too (`@receiver(post_delete, sender=Model)` next to `@receiver(post_save, sender=Model)`), or add a `post_delete` receiver that calls the same invalidation; use `m2m_changed` for a cache built from a many-to-many relation. A model that is never deleted needs no receiver.
- **Exception:** If this is intended, add `{"rule":"cache-invalidated-on-save-only","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-cache-write-in-transaction"></a>

### `python-rules/cache-write-in-transaction`

`<name>` writes the cache inside ``: a rollback undoes the database change but not the cache write, so other requests and nodes keep reading a value or an eviction that never happened until it expires.

- **Labels:** reliability, persistence
- **Allowed form:** Move the cache write after the transaction commits: inside `transaction.on_commit(...)` in Django, after the `with` block of `session.begin()` or in an `after_commit` event in SQLAlchemy; fill an in-memory dict from the committed row after the block.
- **Exception:** If this is intended, add `{"rule":"cache-write-in-transaction","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-cached-rejection"></a>

### `python-rules/cached-rejection`

`<name>`: a cached task or future keeps its failure, so every later call replays it instead of trying again.

- **Labels:** bug, async
- **Allowed form:** Store the task, then clear the attribute in an `except` only while it still holds this attempt: `attempt = asyncio.ensure_future(self._open()); self._connection = attempt; try: return await attempt; except Exception: if self._connection is attempt: self._connection = None; raise`. Cache an async result by awaiting first (`self._value = await load()`), not with `functools.cache`. An exception fits only when keeping the first failure is intended (a startup-only cache).
- **Exception:** If this is intended, add `{"rule":"cached-rejection","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-cancellation-not-propagated"></a>

### `python-rules/cancellation-not-propagated`

`<name>` has a path that consumes cancellation or replaces it with another error.

- **Labels:** reliability, async
- **Allowed form:** After cleanup, use a bare `raise` or re-raise the unchanged caught cancellation. Keep intentional cancellation boundaries in the backend's timeout or cancellation scope; returning a failure result or chaining another error does not propagate cancellation.
- **Exception:** If this is intended, add `{"rule":"cancellation-not-propagated","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-case-mismatched-lookup"></a>

### `python-rules/case-mismatched-lookup`

The key is -cased but `` holds values in their original case, so a value that is not already -case never matches.

- **Labels:** bug
- **Allowed form:** Normalize both sides where the collection is built (`{v.lower() for v in values}`), or compare with `casefold()` on each side.
- **Exception:** If this is intended, add `{"rule":"case-mismatched-lookup","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `CaseMismatchedLookup`](java-nitpicker.md#pmd-casemismatchedlookup), [TypeScript and JavaScript counterpart `nitpicker/no-case-mismatched-lookup`](typescript-nitpicker.md#eslint-nitpicker-no-case-mismatched-lookup), [Go counterpart `go-rules/case-mismatched-lookup`](go-nitpicker.md#go-rules-case-mismatched-lookup)

<a id="python-rules-catch-log-without-exception"></a>

### `python-rules/catch-log-without-exception`

`<name>` logs a caught error without its traceback.

- **Labels:** reliability
- **Allowed form:** Keep the traceback: `logger.exception("message")` or `logger.error("message", exc_info=True)`; the exception as an argument drops it. Re-raising after the log also passes.
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"catch-log-without-exception","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `CatchLogWithoutException`](java-pmd-nitpicker.md#pmd-catchlogwithoutexception), [TypeScript and JavaScript counterpart `nitpicker/structured-catch-logging`](typescript-nitpicker.md#eslint-nitpicker-structured-catch-logging)

<a id="python-rules-check-then-write-race"></a>

### `python-rules/check-then-write-race`

`<name>` reads with `<read>` and decides on `<write>` outside a transaction and without a lock: two callers can both pass the check before either writes.

- **Labels:** bug, persistence
- **Allowed form:** Make the check and the write one atomic step: `get_or_create`, `update_or_create` or an `INSERT ... ON CONFLICT` with a unique constraint, or take a row lock inside one transaction (`select_for_update()` in Django, `with_for_update()` in SQLAlchemy).
- **Exception:** If this is intended, add `{"rule":"check-then-write-race","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-cleanup-skipped-on-failure"></a>

### `python-rules/cleanup-skipped-on-failure`

`<name>`: when the first release raises, the later steps never run, so a connection stays open and the state is not reset.

- **Labels:** reliability
- **Allowed form:** Register every release on `contextlib.ExitStack` or `AsyncExitStack` (`stack.callback(x.close)`, `await stack.enter_async_context(...)`), or `await asyncio.gather(..., return_exceptions=True)` and raise the first failure, or `try:` with the reset in `finally:`. An exception fits only when a failed release should abort the remaining ones.
- **Exception:** If this is intended, add `{"rule":"cleanup-skipped-on-failure","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-client-without-timeout"></a>

### `python-rules/client-without-timeout`

`<name>` has no statement timeout, so a stuck query holds the request and its database connection for good.

- **Labels:** reliability, persistence
- **Allowed form:** Set a statement timeout where the connection is made: `options="-c statement_timeout=30000"` for psycopg (in `connect_args` for a SQLAlchemy engine, in `OPTIONS` for Django), `command_timeout=30` for asyncpg. An exception fits only for a connection meant to wait without a limit, such as a migration runner, or when the database role sets the timeout.
- **Exception:** If this is intended, add `{"rule":"client-without-timeout","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-clock-now"></a>

### `python-rules/clock-now`

`<name>()` reads the clock in domain code.

- **Labels:** maintainability
- **Allowed form:** Take the time as a parameter or a `Callable[[], datetime]` and call `datetime.now(tz=UTC)` in the composition root.
- **Exception:** If this is intended, add `{"rule":"clock-now","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-compatibility-shim"></a>

### `python-rules/compatibility-shim`

`<name>` keeps an old name working.

- **Labels:** simplification
- **Allowed form:** When code moves or is renamed, change every caller in the same change and delete the old name: keep no alias, forwarding function, module `__getattr__`, `@deprecated` marker or deprecation warning. A published library keeps the deprecation of its public names, and that path takes an exception.
- **Fix:** With `nitpicker --fix --rule python-rules/compatibility-shim`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"compatibility-shim","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-conditional-assertion-in-test"></a>

### `python-rules/conditional-assertion-in-test`

Test `<name>` asserts inside an `if` branch or conditional expression.

- **Labels:** tests
- **Allowed form:** Give each outcome its own test with `@pytest.mark.parametrize` and assert unconditionally; a loop may build the data, then one `assert` checks it.
- **Exception:** If this is intended, add `{"rule":"conditional-assertion-in-test","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-constant-lookup-in-loop"></a>

### `python-rules/constant-lookup-in-loop`

`<name>` performs the same constant lookup on every pass of this loop.

- **Labels:** performance
- **Allowed form:** Look up or parse the constant value once at module scope or before the loop and reuse the result.
- **Exception:** If this is intended, add `{"rule":"constant-lookup-in-loop","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `ConstantLookupInLoop`](java-pmd-nitpicker.md#pmd-constantlookupinloop), [TypeScript and JavaScript counterpart `nitpicker/no-constant-lookup-in-loop`](typescript-nitpicker.md#eslint-nitpicker-no-constant-lookup-in-loop)

<a id="python-rules-contract-infrastructure-type"></a>

### `python-rules/contract-infrastructure-type`

Take a repository or a port (a `Protocol` the feature defines) and return frozen dataclasses or domain types from `<name>`: `<type>` is a persistence handle, so every importer of this feature depends on its database session.

- **Labels:** maintainability
- **Allowed form:** Keep a persistence handle inside a repository class, a module named for infrastructure (`adapters.py`, `persistence.py`, `repository.py`, `db.py`, `deps.py`) or a module whose name starts with `_`, and pass it in from the composition root; read a request in the route handler or view and pass the values in.
- **Exception:** If this is intended, add `{"rule":"contract-infrastructure-type","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-copied-constant-in-test"></a>

### `python-rules/copied-constant-in-test`

This literal copies \<name>: when the constant changes, the test keeps checking the old value or stops testing the case it was written for.

- **Labels:** tests
- **Allowed form:** Use `<name>` (or an expression on it, such as `<name> + 1`). If the value is a contract the test pins on purpose, assert it next to the constant (`assert <name> == <value>`).
- **Exception:** If this is intended, add `{"rule":"copied-constant-in-test","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `CopiedConstantInTest`](java-nitpicker.md#pmd-copiedconstantintest), [TypeScript and JavaScript counterpart `nitpicker/no-copied-constant`](typescript-nitpicker.md#eslint-nitpicker-no-copied-constant), [Go counterpart `go-rules/copied-constant-in-test`](go-nitpicker.md#go-rules-copied-constant-in-test)

<a id="python-rules-copy-pasted-tests"></a>

### `python-rules/copy-pasted-tests`

Test `<name>` repeats the body of \<count> others and differs only in its literals.

- **Labels:** tests, maintainability
- **Allowed form:** Put the cases in one table: `@pytest.mark.parametrize("price, total", [(10, 12), (20, 24)])` over one test function, or a loop of `with self.subTest(price=price):` in a `unittest.TestCase`. A test whose copies differ in a call is not a copy.
- **Exception:** If this is intended, add `{"rule":"copy-pasted-tests","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `CopyPastedTest`](java-nitpicker.md#pmd-copypastedtest), [TypeScript and JavaScript counterpart `nitpicker/no-copy-pasted-tests`](typescript-nitpicker.md#eslint-nitpicker-no-copy-pasted-tests), [Go counterpart `go-rules/copy-pasted-tests`](go-nitpicker.md#go-rules-copy-pasted-tests)

<a id="python-rules-credential-shape"></a>

### `python-rules/credential-shape`

A string has the shape of a credential.

- **Labels:** security
- **Allowed form:** Read the credential from the environment in the composition root and pass it in; never commit a key, token, private key or URL with a password.
- **Exception:** If this is intended, add `{"rule":"credential-shape","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-database-alias-not-passed"></a>

### `python-rules/database-alias-not-passed`

`<name>` has the database alias `using` in scope, but `<call>` does not use it: the call goes to the default database, so it misses rows written through the other connection, writes to the wrong database, and a rollback leaves the other half committed.

- **Labels:** bug, persistence
- **Allowed form:** Pass the alias on: `Model.objects.using(using)` or `.db_manager(using)` for a query, `instance.save(using=using)` and `instance.delete(using=using)`, `transaction.atomic(using=using)`, `transaction.set_rollback(True, using=using)` and `transaction.on_commit(func, using=using)`. A queryset already bound with `instance._state.db` is fine. In a data migration take the models from the `apps` argument and the alias from `schema_editor.connection.alias`.
- **Exception:** If this is intended, add `{"rule":"database-alias-not-passed","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-dataloader-batch-result"></a>

### `python-rules/dataloader-batch-result`

The batch function `<name>` returns rows as they come instead of one entry per key in the order of the keys: values reach the wrong callers and a missing row shifts every entry after it.

- **Labels:** bug
- **Allowed form:** Build the result by mapping over the keys: `by_id = {row.pk: row for row in rows}` and `return [by_id.get(key) for key in keys]`, with `None` (or an exception object) for a key that has no row, and `[None] * len(keys)` instead of `[]`.
- **Exception:** If this is intended, add `{"rule":"dataloader-batch-result","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-deleted-item-filter-missing"></a>

### `python-rules/deleted-item-filter-missing`

`<name>` goes over a collection of `<type>` without skipping items flagged by `<flag>`, which most of the project's iterations over `<type>` do (`<flag>`): deleted items take part in the result.

- **Labels:** bug
- **Allowed form:** Skip the flagged items the way the other code does (`<flag>`: a guard on the flag, the project's helper, or the narrowed type). Code that reads deleted items on purpose (undo, restore, trash, sync) belongs in an exception with that reason.
- **Exception:** If this is intended, add `{"rule":"deleted-item-filter-missing","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-delimited-lookup-key"></a>

### `python-rules/delimited-lookup-key`

The key `<name>` joins two strings with a delimiter, so `"a-b"` with `"c"` and `"a"` with `"b-c"` give the same key and one entry overwrites or finds the other.

- **Labels:** bug
- **Allowed form:** Key by a tuple (`(tenant, name)`) or a frozen dataclass or `NamedTuple`, or escape the parts first.
- **Exception:** If this is intended, add `{"rule":"delimited-lookup-key","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `DelimitedLookupKey`](java-pmd-nitpicker.md#pmd-delimitedlookupkey), [TypeScript and JavaScript counterpart `nitpicker/no-ambiguous-lookup-key`](typescript-nitpicker.md#eslint-nitpicker-no-ambiguous-lookup-key), [Go counterpart `go-rules/delimited-lookup-key`](go-nitpicker.md#go-rules-delimited-lookup-key)

<a id="python-rules-discarded-new-value"></a>

### `python-rules/discarded-new-value`

`<name>` returns a new value and leaves the receiver unchanged, so as a statement it does nothing and the code goes on with the old value.

- **Labels:** bug
- **Allowed form:** Assign or return the result: `query = query.filter(...)`, `expires = expires.replace(microsecond=0)`. To test `delete()`, `get_or_create()` or `update_or_create()`, unpack the tuple (`count, _ = query.delete()`, `row, created = ...`) and test the part you mean.
- **Exception:** If this is intended, add `{"rule":"discarded-new-value","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-django-types-missing"></a>

### `python-rules/django-types-missing`

Django is a dependency but no Django type plugin is configured, so mypy and pyright see `null=True` fields, `.first()` and `dict.get` as non-optional and the strict checks miss the `None` uses.

- **Labels:** maintainability
- **Allowed form:** Add `django-stubs` with its mypy plugin (`plugins = ["mypy_django_plugin.main"]` and a `[tool.django-stubs]` settings module), or `django-types` for pyright; nitpicker does not change the type checker configuration itself.
- **Exception:** If this is intended, add `{"rule":"django-types-missing","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-dual-write-without-outbox"></a>

### `python-rules/dual-write-without-outbox`

`<name>` writes to the database with `<write>` and publishes a message with `<publish>` in two separate steps: the message can be sent for a change that is rolled back, or the change can commit and the message never be sent.

- **Labels:** reliability, persistence
- **Allowed form:** Write an outbox row in the same transaction as the change (a database write only) and let a relay publish it: a function that reads the unsent outbox rows, publishes each and then marks that row sent is the relay and is not reported. Change data capture and a database-backed queue give the same guarantee.
- **Exception:** If this is intended, add `{"rule":"dual-write-without-outbox","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-eager-relationship"></a>

### `python-rules/eager-relationship`

`<name>` loads its related rows on every query of the model.

- **Labels:** performance, persistence
- **Allowed form:** Leave `lazy` at its default (or set `lazy="raise"`) and load the relation on the queries that need it: `select(Order).options(selectinload(Order.lines))`. An exception fits only for a small lookup relation that every read of the model needs.
- **Exception:** If this is intended, add `{"rule":"eager-relationship","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-early-wait-on-started-work"></a>

### `python-rules/early-wait-on-started-work`

`<name>` is awaited before independent work that does not use its result.

- **Labels:** performance, async
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Allowed form:** Move the wait to where the result is first used, so that the independent work overlaps with the task. An exception fits only when the later work relies on the task having finished (shared state, a file or row it writes, a required order).
- **Exception:** If this is intended, add `{"rule":"early-wait-on-started-work","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `EarlyWaitOnStartedWork`](java-pmd-nitpicker.md#pmd-earlywaitonstartedwork), [TypeScript and JavaScript counterpart `nitpicker/no-early-wait-on-started-work`](typescript-nitpicker.md#eslint-nitpicker-no-early-wait-on-started-work)

<a id="python-rules-empty-filter-condition"></a>

### `python-rules/empty-filter-condition`

The argument of `<name>()`: can be an empty `Q()`.

- **Labels:** bug, persistence
- **Allowed form:** Handle the empty case on its own: `queryset.none()`, `pk__in=ids` (an empty list matches nothing) instead of a `Q` built from the members, or an explicit `if not ids:` check before the query; in SQLAlchemy check the list before `or_(*items)` or `and_(*items)`.
- **Exception:** If this is intended, add `{"rule":"empty-filter-condition","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-empty-sequence-access"></a>

### `python-rules/empty-sequence-access`

`<name>` reads the first, last, smallest or largest item of a sequence that can be empty here, and nothing in the code shows it has an item: an empty one raises an error and fails the whole request.

- **Labels:** bug
- **Allowed form:** Handle the empty case: give `min`/`max` a `default=` (`max(items, default=None)`), check first (`if items:` or `if len(items) > 0:`, or return early when it is empty), take the item with `next(iter(items), None)` and for a queryset `qs.first()` or `qs.last()`, or catch `ValueError` or `IndexError` around the call.
- **Exception:** If this is intended, add `{"rule":"empty-sequence-access","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-enum-string-constants"></a>

### `python-rules/enum-string-constants`

\<name> are string constants that belong in one enum.

- **Labels:** maintainability
- **Allowed form:** Declare an enum: `class Status(enum.StrEnum): ACTIVE = "active"` on Python 3.11+, otherwise `class Status(str, enum.Enum)`.
- **Exception:** If this is intended, add `{"rule":"enum-string-constants","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-env-none-only-check"></a>

### `python-rules/env-none-only-check`

`<name>` is tested only for being missing, so an empty value counts as set: `<name>=` gives `""`, which passes `is not None` and `in os.environ` and skips a `getenv` default.

- **Labels:** bug
- **Allowed form:** Test the value for truth: `if not os.environ.get("API_URL"):`, `os.environ.get("PORT") or "8000"` instead of a default argument, or `.strip()` first when blanks count as empty. An exception fits only when an empty value is a real setting here.
- **Exception:** If this is intended, add `{"rule":"env-none-only-check","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-except-misses-raised-exception"></a>

### `python-rules/except-misses-raised-exception`

`<name>` can also raise , which the `except` clause does not list: that failure escapes the handler and crashes the request or task instead of taking the fallback or error path; add `` to the handler.

- **Labels:** bug, reliability
- **Allowed form:** Catch the common base: `except ValueError` for `json.loads` and `request.json()` (it covers `JSONDecodeError` and `UnicodeDecodeError`), `except (ValueError, TypeError, OverflowError)` for `timedelta(**value)` built from input. `except Exception` fits when any failure should take the same path.
- **Exception:** If this is intended, add `{"rule":"except-misses-raised-exception","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-exception-format-arguments"></a>

### `python-rules/exception-format-arguments`

`<name>` is built like a logger call: it stores the message and the extra arguments as a tuple and never formats them, so the text keeps its placeholder and the traceback prints the tuple.

- **Labels:** bug, maintainability
- **Allowed form:** Format the text before building the exception: `raise ValueError(f"path {path} not found")`, or `"path %s not found" % path`, or `.format(path)`.
- **Exception:** If this is intended, add `{"rule":"exception-format-arguments","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-exhaustive-enum-predicate"></a>

### `python-rules/exhaustive-enum-predicate`

These comparisons list only some members of `<enum>`, so a member added later is silently classified as the default.

- **Labels:** bug
- **Allowed form:** Classify every member with a `match` that ends in `case _: assert_never(value)` (or an `if`/`elif` chain that ends in `else: assert_never(value)`), so the type checker fails when a member is added.
- **Exception:** If this is intended, add `{"rule":"exhaustive-enum-predicate","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-exit-status-zero-on-failure"></a>

### `python-rules/exit-status-zero-on-failure`

`<name>` right after an error message ends the program with status 0, so scripts and CI jobs treat the failure as a success.

- **Labels:** bug, reliability
- **Allowed form:** Exit with a non-zero status: `raise SystemExit(1)`, `raise SystemExit(f"Invalid arguments: {err}")` (a message exits with status 1) or `sys.exit(1)`, or raise `click.ClickException(...)` or `typer.Exit(code=1)`. Run a program with `subprocess.run(..., check=True)` or end with `sys.exit(result.returncode)`; after a failed result, exit non-zero instead of only printing it.
- **Exception:** If this is intended, add `{"rule":"exit-status-zero-on-failure","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-expanding-replacement"></a>

### `python-rules/expanding-replacement`

The replacement `<name>` is built at run time, and `re.sub` reads `\1`, `\g<name>` and backslash escapes in it.

- **Labels:** bug
- **Allowed form:** Pass a function: `re.sub(pattern, lambda _: value, text)` inserts the value as it is. A constant template such as `r"\1b"` is fine.
- **Exception:** If this is intended, add `{"rule":"expanding-replacement","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `ExpandingReplacement`](java-nitpicker.md#pmd-expandingreplacement), [TypeScript and JavaScript counterpart `nitpicker/no-expanding-replacement-string`](typescript-nitpicker.md#eslint-nitpicker-no-expanding-replacement-string), [Go counterpart `go-rules/expanding-replacement`](go-nitpicker.md#go-rules-expanding-replacement)

<a id="python-rules-explicit-any"></a>

### `python-rules/explicit-any`

`<name>` is typed with an explicit `Any`.

- **Labels:** maintainability
- **Allowed form:** Write the concrete type, a `Protocol`, a `TypeVar`, a `ParamSpec` or `object` (`dict[str, object]`, `Callable[..., object]`).
- **Exception:** If this is intended, add `{"rule":"explicit-any","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-falsy-default"></a>

### `python-rules/falsy-default`

`<name>` replaces a falsy argument with a default, so `0`, `""`, `[]` and `False` count as not given.

- **Labels:** bug
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Allowed form:** Test for `None` only: `limit if limit is not None else DEFAULT_LIMIT`, or `if limit is None: limit = DEFAULT_LIMIT`; for a queryset, `qs if qs is not None else Row.objects.all()`.
- **Fix:** With `nitpicker --fix --rule python-rules/falsy-default`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"falsy-default","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-filter-model-mismatch"></a>

### `python-rules/filter-model-mismatch`

`<name>` filters a relation to `<model>` but takes its choices from the `<queryset>` queryset, so it offers rows of the wrong model and the filter matches nothing or the wrong rows.

- **Labels:** bug, persistence
- **Allowed form:** Give `ModelChoiceFilter` and `ModelMultipleChoiceFilter` the queryset of the model the relation points to (`queryset=ProviderAccount.objects.all()`), and set `to_field_name` to a field of that model such as `slug` or `pk`.
- **Exception:** If this is intended, add `{"rule":"filter-model-mismatch","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-filter-unescaped-value"></a>

### `python-rules/filter-unescaped-value`

`` is put into an LDAP search filter as plain text, so a parenthesis, `*`, quote or backslash in it changes which entries match or makes the filter invalid.

- **Labels:** bug, security
- **Allowed form:** Escape the value for the filter: `from ldap3.utils.conv import escape_filter_chars` (or `ldap.filter.escape_filter_chars`) and write `f"(&(objectClass=person)(uid={escape_filter_chars(username)}))"`, or let `ldap.filter.filter_format("(uid=%s)", [username])` do it. For a SCIM filter: Put the value in double quotes and escape the quotes and backslashes in it, for example with `json.dumps(username)` or a small `scim_quote(value)` helper: `f"userName eq {json.dumps(username)}"`. A value that is a constant needs no escaping.
- **Exception:** If this is intended, add `{"rule":"filter-unescaped-value","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-float-equality-in-test"></a>

### `python-rules/float-equality-in-test`

`<name>` is compared exactly in a test, so rounding makes it fail.

- **Labels:** tests
- **Allowed form:** Compare with a tolerance: `assert total == pytest.approx(0.3)` (it also takes lists and dicts), `math.isclose(total, 0.3)`, or `self.assertAlmostEqual(total, 0.3)`.
- **Exception:** If this is intended, add `{"rule":"float-equality-in-test","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-forwarding-method-alias"></a>

### `python-rules/forwarding-method-alias`

`<name>` only forwards its parameters to `` and has the same signature.

- **Labels:** simplification
- **Allowed form:** Call the target method directly and delete the alias.
- **Exception:** If this is intended, add `{"rule":"forwarding-method-alias","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-forwarding-wrapper"></a>

### `python-rules/forwarding-wrapper`

`<name>` only forwards its parameters to `<target>`, with the same parameter and return types.

- **Labels:** simplification
- **Allowed form:** Call the target directly and delete the wrapper; to keep the name, import the target under it (`from module import target as name`) or bind it (`name = target`).
- **Fix:** With `nitpicker --fix --rule python-rules/forwarding-wrapper`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"forwarding-wrapper","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-frozen-dataclass"></a>

### `python-rules/frozen-dataclass`

Dataclass \<name> is not frozen.

- **Labels:** maintainability
- **Allowed form:** Declare records as `@dataclass(frozen=True)` and build a changed copy with `dataclasses.replace`.
- **Fix:** With `nitpicker --fix --rule python-rules/frozen-dataclass`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"frozen-dataclass","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-future-without-exception"></a>

### `python-rules/future-without-exception`

`<name>` is completed only by `set_result` from a callback, so when the work behind the callback fails the future never completes and whoever awaits it waits forever.

- **Labels:** bug, async
- **Allowed form:** Give the callback a failure path that calls `set_exception` (`register(reply.set_result, reply.set_exception)`, or `except Exception as error: reply.set_exception(error)` around the work), or await a coroutine API that raises by itself, such as `loop.run_in_executor(...)` or `asyncio.to_thread(...)`.
- **Exception:** If this is intended, add `{"rule":"future-without-exception","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-generated-member-cycle"></a>

### `python-rules/generated-member-cycle`

The generated `==` and `hash()` can follow `<name>` around the cycle \<Class>.\<field> -> \<Other>.\<back> -> \<Class>, so comparing or hashing two objects of the cycle recurses until RecursionError.

- **Labels:** bug
- **Allowed form:** Leave the back reference out of the comparison: `field(compare=False)` in a dataclass, `attrs.field(eq=False)` in an attrs class. A field that only ever points down a tree, never back up, is the intended case.
- **Exception:** If this is intended, add `{"rule":"generated-member-cycle","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-generic-name"></a>

### `python-rules/generic-name`

`<name>` has a generic name.

- **Labels:** style
- **Allowed form:** Name it for its job (`price_rounding.py`, `OrderRepository`); shared logic that belongs to no feature lives in `shared/` under a name that says what it does.
- **Exception:** If this is intended, add `{"rule":"generic-name","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-gettext-format-mismatch"></a>

### `python-rules/gettext-format-mismatch`

The arguments of `<name>` do not fit the placeholders of the translated text: .

- **Labels:** bug
- **Allowed form:** Format after the translation lookup and give each placeholder its name: `_("Visit {location}").format(location=place)`, `_("Failed: {messages}").format(messages=text)`.
- **Exception:** If this is intended, add `{"rule":"gettext-format-mismatch","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-global-state-leak-in-test"></a>

### `python-rules/global-state-leak-in-test`

`<name>` changes process-wide state in a test and nothing puts it back, so the tests after it depend on the order they run in.

- **Labels:** tests
- **Allowed form:** Let pytest undo it: `monkeypatch.setenv`, `monkeypatch.setattr` or `mock.patch.dict(os.environ, ...)`, or save the old value and restore it in `finally`, after `yield` in a fixture, or in `tearDown`.
- **Exception:** If this is intended, add `{"rule":"global-state-leak-in-test","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-growing-process-arguments"></a>

### `python-rules/growing-process-arguments`

`<name>` passes a list that grows with the project (a file listing, glob result or path list) in child process arguments, which fails with `E2BIG` ("Argument list too long") on a large project.

- **Labels:** bug
- **Allowed form:** Pass the list another way: an argument file (`@args.txt`), standard input, a file-list option (`--files-from`), the `CLASSPATH` environment variable for a class path, or the list split into chunks.
- **Exception:** If this is intended, add `{"rule":"growing-process-arguments","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `GrowingProcessArguments`](java-pmd-nitpicker.md#pmd-growingprocessarguments), [TypeScript and JavaScript counterpart `nitpicker/no-growing-process-arguments`](typescript-nitpicker.md#eslint-nitpicker-no-growing-process-arguments)

<a id="python-rules-hand-split-http-header"></a>

### `python-rules/hand-split-http-header`

`<name>` splits a structured header by hand, which breaks on quoted values, whitespace around separators and quality weights.

- **Labels:** bug
- **Allowed form:** Parse it: `email.message.Message` (`get_content_type()`, `get_params()`), `werkzeug.http` (`parse_options_header`, `parse_accept_header`, `parse_cache_control_header`, `parse_etags`) or `http.cookies.SimpleCookie`. A library that is itself the parser takes an exception.
- **Exception:** If this is intended, add `{"rule":"hand-split-http-header","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `HandSplitHttpHeader`](java-pmd-nitpicker.md#pmd-handsplithttpheader), [TypeScript and JavaScript counterpart `nitpicker/no-raw-http-value`](typescript-nitpicker.md#eslint-nitpicker-no-raw-http-value), [Go counterpart `go-rules/hand-split-http-header`](go-nitpicker.md#go-rules-hand-split-http-header)

<a id="python-rules-handle-unreleased-on-close"></a>

### `python-rules/handle-unreleased-on-close`

`<name>` registers a timer, callback or signal handler that the close method never cancels, so it fires after close and registrations pile up on each start.

- **Labels:** reliability
- **Allowed form:** Keep the handle (`self._handle = loop.call_later(...)`) and call `self._handle.cancel()` in the close method, remove a signal handler with `loop.remove_signal_handler(...)` there, or stop a `threading.Timer` with `cancel()`. An exception fits only when the timer or handler dies with this object.
- **Exception:** If this is intended, add `{"rule":"handle-unreleased-on-close","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-handler-entity-type"></a>

### `python-rules/handler-entity-type`

Take and return a separate schema (a Pydantic model or a frozen dataclass) in the return type of route handler `<name>` and map `<Entity>` to it in the service: `<Entity>` is a ORM entity, so the response serializes every column and loaded relation and ties the API to the database schema.

- **Labels:** maintainability
- **Allowed form:** A SQLModel class without `table=True` or a django-ninja `Schema` is a schema, not an entity.
- **Exception:** If this is intended, add `{"rule":"handler-entity-type","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-handwritten-boundary-guard"></a>

### `python-rules/handwritten-boundary-guard`

`<name>` checks untrusted data by hand.

- **Labels:** maintainability
- **Allowed form:** Parse untrusted input once at the boundary with pydantic (`Model.model_validate(data)`) in an `adapters/` package, not with `isinstance` checks or a `TypeGuard`.
- **Exception:** If this is intended, add `{"rule":"handwritten-boundary-guard","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-hardcoded-secret"></a>

### `python-rules/hardcoded-secret`

The value of `<name>` is a hardcoded secret.

- **Labels:** security
- **Allowed form:** Read the secret from the environment in the composition root (`os.environ["API_TOKEN"]`) and pass it in; keep placeholders such as `"changeme"` out of production code.
- **Exception:** If this is intended, add `{"rule":"hardcoded-secret","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-head-cut-error-output"></a>

### `python-rules/head-cut-error-output`

`<name>` keeps only the start of tool output in an error, dropping the failing task, cause or summary printed at the end.

- **Labels:** bug
- **Allowed form:** Keep the end of the output (`stderr[-4000:]`), or keep both the start and the end with a marker between them.
- **Exception:** If this is intended, add `{"rule":"head-cut-error-output","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `HeadCutErrorOutput`](java-pmd-nitpicker.md#pmd-headcuterroroutput), [TypeScript and JavaScript counterpart `nitpicker/no-head-cut-error-output`](typescript-nitpicker.md#eslint-nitpicker-no-head-cut-error-output)

<a id="python-rules-host-port-colon-split"></a>

### `python-rules/host-port-colon-split`

`<name>` is split on `:` as a host, but an IPv6 literal (`[::1]:3000`) has colons of its own, so the host becomes `[` and the port is lost or wrong.

- **Labels:** bug
- **Allowed form:** Parse it: `urllib.parse.urlsplit("//" + host)` and read `.hostname` and `.port`, or `ipaddress.ip_address` for a bare address.
- **Exception:** If this is intended, add `{"rule":"host-port-colon-split","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `HostPortColonSplit`](java-pmd-nitpicker.md#pmd-hostportcolonsplit), [TypeScript and JavaScript counterpart `nitpicker/no-host-port-colon-split`](typescript-nitpicker.md#eslint-nitpicker-no-host-port-colon-split), [Go counterpart `go-rules/host-port-colon-split`](go-nitpicker.md#go-rules-host-port-colon-split)

<a id="python-rules-http-value-case"></a>

### `python-rules/http-value-case`

`<name>` compares exact text, but media types, charsets, encodings, hosts, cookie name prefixes and file extensions are case-insensitive, so `Application/JSON` or `photo.PNG` is missed.

- **Labels:** bug
- **Allowed form:** Normalise first (`value.lower()` or `value.casefold()`) and compare that, or parse it: `email.message.Message.get_content_type()` or `werkzeug.http.parse_options_header` for media types, `http.cookies.SimpleCookie` for cookies. Look a header up through the request mapping (`request.headers["content-type"]`), which ignores case, and key a MIME table by `suffix.lower()`.
- **Exception:** If this is intended, add `{"rule":"http-value-case","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `HttpValueCase`](java-pmd-nitpicker.md#pmd-httpvaluecase), [TypeScript and JavaScript counterpart `nitpicker/no-raw-http-value`](typescript-nitpicker.md#eslint-nitpicker-no-raw-http-value), [Go counterpart `go-rules/http-value-case`](go-nitpicker.md#go-rules-http-value-case)

<a id="python-rules-http-without-timeout"></a>

### `python-rules/http-without-timeout`

`<name>` can wait forever: it has no timeout.

- **Labels:** reliability
- **Allowed form:** Pass a timeout in seconds: `urllib.request.urlopen(url, timeout=10)`, `session.get(url, timeout=10)`, or set `socket.setdefaulttimeout(10)` once at startup for `urllib`; an `httpx` client keeps its 5 second default unless you pass another number (`httpx.Client(timeout=10)`), never `timeout=None`.
- **Fix:** With `nitpicker --fix --rule python-rules/http-without-timeout`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"http-without-timeout","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `HttpWithoutTimeout`](java-pmd-nitpicker.md#pmd-httpwithouttimeout), [Go counterpart `go-rules/http-without-timeout`](go-nitpicker.md#go-rules-http-without-timeout), [Rust counterpart `no-http-client-without-timeout`](rust-nitpicker.md#rust-rules-no-http-client-without-timeout)

<a id="python-rules-import-time-effect"></a>

### `python-rules/import-time-effect`

`<name>()` runs when the module is imported, so every import, tests included, performs it.

- **Labels:** maintainability
- **Allowed form:** Move the call into a function and call that from the composition root (`main.py`, a `create_app` factory) or under `if __name__ == "__main__":`, passing the result in.
- **Exception:** If this is intended, add `{"rule":"import-time-effect","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-in-memory-query"></a>

### `python-rules/in-memory-query`

`<name>` rows are counted, filtered, sorted or aggregated in Python after a query loaded them all, when the database could do it.

- **Labels:** performance, persistence
- **Allowed form:** Ask the database: `.count()` or `.exists()` instead of `len()` or a truth test; `.filter()`/`.exclude()` (Django) or `.where()` (SQLAlchemy) instead of a comprehension, `filter()` or `next()`, and `.filter(...).exists()` instead of `any()` or `all()`; `.order_by()` instead of `sorted()`, `.sort()` or `max(key=)`; `.aggregate()`/`.annotate()` (Django) or `func.sum`/`func.count` with `group_by` (SQLAlchemy) instead of `sum()`, `max()`, `min()` or `Counter`. An exception fits only for a small fixed lookup table that is meant to be loaded whole.
- **Exception:** If this is intended, add `{"rule":"in-memory-query","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `SpringDataFilterInQuery`](java-pmd-nitpicker.md#pmd-springdatafilterinquery), [TypeScript and JavaScript counterpart `nitpicker/no-in-memory-query`](typescript-nitpicker.md#eslint-nitpicker-no-in-memory-query)

<a id="python-rules-in-memory-update"></a>

### `python-rules/in-memory-update`

`<name>` rows are loaded only to set `` to the same value on each and save them back, which one update statement does without loading the rows.

- **Labels:** performance, persistence
- **Allowed form:** Update them in the database: `Order.objects.filter(...).update(status="expired")` (and `.delete()` for removal) changes every row in one statement without loading any. Keep the loop for a model with hooks that a bulk statement skips: a `save()` override, `pre_save` or `post_save` receivers, `before_update` listeners, `auto_now` fields or a version column, which this rule leaves alone. An exception fits only when the rows must go through those hooks one at a time.
- **Exception:** If this is intended, add `{"rule":"in-memory-update","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-inconsistent-attribute-locking"></a>

### `python-rules/inconsistent-attribute-locking`

\<name>: a thread or task that writes here races with the locked writer, so an update is lost or another reader sees a stale value.

- **Labels:** bug
- **Allowed form:** Hold the same lock for every write of the attribute (`with self.lock:` or `async with self.lock:`), or keep the state where only the lock holder changes it (a method that takes the lock and returns the new value). `__init__`, `__new__`, `__post_init__`, a write in a nested function or lambda, a method the class calls while it holds a lock, a decorated method and a method that calls `acquire()` are not reported.
- **Exception:** If this is intended, add `{"rule":"inconsistent-attribute-locking","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-index-bound-off-by-one"></a>

### `python-rules/index-bound-off-by-one`

`<name>` lets an index equal to the length through before the read, so the read raises `IndexError`.

- **Labels:** bug
- **Allowed form:** Reject with `index >= len(items)` (or accept with `index < len(items)`) before the read; `>` and `<=` are right only for an insertion position.
- **Exception:** If this is intended, add `{"rule":"index-bound-off-by-one","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `IndexBoundOffByOne`](java-nitpicker.md#pmd-indexboundoffbyone), [TypeScript and JavaScript counterpart `nitpicker/no-index-bound-off-by-one`](typescript-nitpicker.md#eslint-nitpicker-no-index-bound-off-by-one), [Go counterpart `go-rules/index-bound-off-by-one`](go-nitpicker.md#go-rules-index-bound-off-by-one)

<a id="python-rules-internal-module-patch"></a>

### `python-rules/internal-module-patch`

The test replaces `<name>`, code of the project itself, by patching it where it lives, so it is tied to the module layout and the real wiring is never exercised.

- **Labels:** tests
- **Allowed form:** Take the collaborator as a parameter or constructor argument and pass a fake: `Checkout(FakeMailer()).pay()` or `bill(order, mailer=FakeMailer())`. Patch only third-party and standard-library targets (`time.sleep`, `requests.get`). An exception fits only for code that cannot take a parameter, such as a module-level singleton read at import time or a framework hook.
- **Exception:** If this is intended, add `{"rule":"internal-module-patch","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `StaticMockOfProjectType`](java-pmd-nitpicker.md#pmd-staticmockofprojecttype), [TypeScript and JavaScript counterpart `nitpicker/no-internal-module-mocks`](typescript-nitpicker.md#eslint-nitpicker-no-internal-module-mocks)

<a id="python-rules-io-in-domain"></a>

### `python-rules/io-in-domain`

`<name>` does input or output in domain code.

- **Labels:** maintainability
- **Allowed form:** Keep `domain/` pure: define a `Protocol` in the domain and implement it in `adapters/`, then pass the adapter in.
- **Exception:** If this is intended, add `{"rule":"io-in-domain","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-io-in-loop"></a>

### `python-rules/io-in-loop`

`<name>` sends a remote request once per item of a loop.

- **Labels:** performance
- **Allowed form:** Batch it: use an endpoint that takes all items in one request, or send fixed-size chunks of the items (`itertools.batched`). When there is none, run the requests concurrently with a bound: an `asyncio.Semaphore` (or anyio and trio `CapacityLimiter`) inside the task, or a `ThreadPoolExecutor(max_workers=n)`. The `unbounded-fan-out` rule checks the bound of a concurrent fan-out.
- **Exception:** If this is intended, add `{"rule":"io-in-loop","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-iterator-read-twice"></a>

### `python-rules/iterator-read-twice`

`<name>` is a generator or iterator that is read more than once: the first read uses it up, so a later loop, membership test or forwarded call sees nothing.

- **Labels:** bug
- **Allowed form:** Materialize it once (`items = list(items)`, `tuple(...)`), or split it with `itertools.tee`; take a `Collection` or `Sequence` and convert at the boundary. In a Django `save` override, write `update_fields = kwargs["update_fields"] = list(update_fields)` before the first test.
- **Exception:** If this is intended, add `{"rule":"iterator-read-twice","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-job-item-failure-stops-run"></a>

### `python-rules/job-item-failure-stops-run`

`<name>` is a job whose loop calls `<call>` for each item with no `try` around the work of one item: the first item that raises stops every item after it until the next run, and an item that keeps failing blocks the rest for good.

- **Labels:** reliability
- **Allowed form:** Wrap the work for one item in `try`/`except` that records the failure and goes on, enqueue one task per item (`task.delay(item)`) so the queue isolates them, or collect the results and report the failures after the loop. A job that must fail the whole run on purpose belongs in an exception with that reason.
- **Exception:** If this is intended, add `{"rule":"job-item-failure-stops-run","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-jvm-heap-without-goal"></a>

### `python-rules/jvm-heap-without-goal`

`<name>` starts JVMs in a loop or pool with a heap ceiling (`-Xmx` or `-XX:MaxRAMPercentage`) and no heap goal, so each JVM grows toward its ceiling and the JVMs together hold far more than their live data.

- **Labels:** reliability, performance
- **Allowed form:** Add `-XX:GCTimeRatio=4` (or `-XX:SoftMaxHeapSize` with ZGC) next to the ceiling.
- **Exception:** If this is intended, add `{"rule":"jvm-heap-without-goal","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `JvmHeapWithoutGoal`](java-pmd-nitpicker.md#pmd-jvmheapwithoutgoal), [TypeScript and JavaScript counterpart `nitpicker/require-jvm-heap-goal`](typescript-nitpicker.md#eslint-nitpicker-require-jvm-heap-goal)

<a id="python-rules-lazy-relation-in-loop"></a>

### `python-rules/lazy-relation-in-loop`

`<name>` is a lazy relationship: `the query` fetches the `<name>` rows without it, so each item of the loop runs one more query.

- **Labels:** performance, persistence
- **Allowed form:** Fetch it in the query: `select_related("customer")` for a foreign key or one-to-one field, `prefetch_related("items")` or `Prefetch(...)` for a reverse or many-to-many relation; or read only the columns you need with `values()`.
- **Exception:** If this is intended, add `{"rule":"lazy-relation-in-loop","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-linear-lookup-in-loop"></a>

### `python-rules/linear-lookup-in-loop`

`<name` is scanned for one `item<name>` on every pass of the loop, and it does not change in between.

- **Labels:** performance
- **Allowed form:** Build a `dict` once before the loop (`{item<name>: item for item in <name}`) and use `get` or `in`. An exception fits only for a list that always stays a handful of items, or items that cannot be hashed.
- **Exception:** If this is intended, add `{"rule":"linear-lookup-in-loop","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-list-used-as-set"></a>

### `python-rules/list-used-as-set`

`<name>` gets `append` and is searched with `in` inside a loop or a nested function, so every search scans the whole list.

- **Labels:** performance
- **Allowed form:** Keep it in a `set()` (`add`, `in`), or a `dict` used as an ordered set when the order matters (`seen[item] = None`, `list(seen)`). An exception fits only for a list that always stays a handful of items, or items that cannot be hashed.
- **Exception:** If this is intended, add `{"rule":"list-used-as-set","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-lock-order-inversion"></a>

### `python-rules/lock-order-inversion`

\<name>: two threads or tasks that run both can each hold one lock and wait forever for the other, a deadlock that no test reliably shows.

- **Labels:** bug
- **Allowed form:** Take nested locks in one order everywhere in the class (if any path takes `self.a` and then `self.b`, no path takes `self.b` and then `self.a`), or guard the state with one lock. Only locks held in attributes of the class or the module (`self.lock`, `Registry.LOCK`) are compared, when they are built there from `threading.Lock`, `threading.RLock`, `threading.Condition`, a one-slot `threading.Semaphore` or an `asyncio`, AnyIO or Trio lock, or are named like a lock where the build is out of sight; a lock passed in, held in a local or taken in a called method is not followed.
- **Exception:** If this is intended, add `{"rule":"lock-order-inversion","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-log-and-rethrow"></a>

### `python-rules/log-and-rethrow`

`<name>` logs the caught error and then the handler raises it, so one failure is reported twice: here and again where it is finally handled, and the log shows an error even when a caller handles it on purpose.

- **Labels:** maintainability
- **Allowed form:** Log it once: raise with the cause (`raise DomainError(...) from error`, or a bare `raise`) and let the handler that deals with it log it, or log it here and handle it (a fallback or an error response) without raising. A debug or info log is fine.
- **Exception:** If this is intended, add `{"rule":"log-and-rethrow","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-logger-in-domain"></a>

### `python-rules/logger-in-domain`

`<name>` is imported into domain code.

- **Labels:** maintainability
- **Allowed form:** Return a result that says what happened, or raise a domain error, and let `adapters/` or the composition root log it.
- **Exception:** If this is intended, add `{"rule":"logger-in-domain","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-malformed-query-text"></a>

### `python-rules/malformed-query-text`

The query parts join into `......`, which runs two words together.

- **Labels:** bug, persistence
- **Allowed form:** Give each comparison an operand or bind placeholder (`LIKE %s`), give each INSERT column one value, and start each appended fragment with a space.
- **Exception:** If this is intended, add `{"rule":"malformed-query-text","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `MalformedQueryText`](java-nitpicker.md#pmd-malformedquerytext), [TypeScript and JavaScript counterpart `nitpicker/no-malformed-query-text`](typescript-nitpicker.md#eslint-nitpicker-no-malformed-query-text), [Go counterpart `go-rules/malformed-query-text`](go-nitpicker.md#go-rules-malformed-query-text)

<a id="python-rules-managed-resource-outside-composition-root"></a>

### `python-rules/managed-resource-outside-composition-root`

`<name>` builds a managed resource (a connection pool, client, engine or app) outside the composition root.

- **Labels:** maintainability
- **Allowed form:** Build the engine, pool, client or app once in the composition root (`main.py`, `server.py` or `composition_root.py` of the root package, or a `composition_root/` package) and pass it to the code that uses it as a parameter or constructor argument. An exception fits only for a script or tool outside the application that owns its own short-lived resource.
- **Exception:** If this is intended, add `{"rule":"managed-resource-outside-composition-root","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-managed-resource-construction-outside-composition-roots`](typescript-nitpicker.md#eslint-nitpicker-no-managed-resource-construction-outside-composition-roots)

<a id="python-rules-many-to-many-cascade-delete"></a>

### `python-rules/many-to-many-cascade-delete`

The many-to-many relationship `<name>` deletes related rows that other owners still share.

- **Labels:** bug, persistence
- **Allowed form:** Cascade only `"save-update, merge"` on a `secondary=` (or `link_model=`) relationship; deleting the owner already deletes its rows in the association table.
- **Exception:** If this is intended, add `{"rule":"many-to-many-cascade-delete","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-message-tuple-argument"></a>

### `python-rules/message-tuple-argument`

`<name>` is a tuple used as a log or exception message, so the text shows the tuple itself and the placeholders are never filled.

- **Labels:** bug
- **Allowed form:** Pass the format and its values as separate arguments: `logger.info("Processing %s for %s", item, user)`, or format first for an exception: `ValueError("Processing %s for %s" % (item, user))`. Remove a stray trailing comma that turned a message into a tuple.
- **Exception:** If this is intended, add `{"rule":"message-tuple-argument","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-missing-key-subscript"></a>

### `python-rules/missing-key-subscript`

`<name>` raises `KeyError` for a key that is not there, and the request or the update fails with it.

- **Labels:** bug
- **Allowed form:** Read it with `.get(key)` and handle the missing case: `plan = request.session.get(KEY)`, then `if plan is None: return redirect(...)`; for a coordinator, `device = self.coordinator.data.get(self._device_id)` and `return device.temperature if device is not None else None`. A `key in mapping` test before the read or a `try` that catches `KeyError` also fits; a pydantic model or `TypedDict` states the keys once.
- **Exception:** If this is intended, add `{"rule":"missing-key-subscript","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-mock-without-spec"></a>

### `python-rules/mock-without-spec`

`<name>` has no spec, so it answers any attribute and any call and keeps passing when the class changes.

- **Labels:** tests
- **Allowed form:** Give the stand-in the shape of what it replaces: `Mock(spec=Mailer)` or `create_autospec(Mailer, instance=True)` for a mock, `patch("shop.checkout.send", autospec=True)` or `new=` with a fake for a patch, or pass a hand-written fake.
- **Exception:** If this is intended, add `{"rule":"mock-without-spec","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-mocked-subject-in-test"></a>

### `python-rules/mocked-subject-in-test`

`<name>` is part of the module this test is named after, so the test replaces the code it should check.

- **Labels:** tests
- **Allowed form:** Run the real code: pass its collaborators in (a parameter, a constructor argument or a fixture) and give the test a fake of them, test a helper through the public function that calls it, and patch only what the module imports (`patch("shop.cart.requests.get")`).
- **Exception:** If this is intended, add `{"rule":"mocked-subject-in-test","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-module-level-mutable-state"></a>

### `python-rules/module-level-mutable-state`

`<name>` changes a module-level collection.

- **Labels:** maintainability
- **Allowed form:** Keep the state in an object that is created in the composition root and passed in, or build a new immutable value and return it. A registry filled once at import time (a decorator that adds the function to a table) is not run-time state; the exception route below covers its path.
- **Exception:** If this is intended, add `{"rule":"module-level-mutable-state","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-module-state-in-domain"></a>

### `python-rules/module-state-in-domain`

Domain code uses the module state `<name>`.

- **Labels:** maintainability
- **Allowed form:** Receive the state as a parameter and return the new value; the composition root creates the object and passes it in.
- **Exception:** If this is intended, add `{"rule":"module-state-in-domain","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-multiple-collection-joins"></a>

### `python-rules/multiple-collection-joins`

`<name>` and `` are both collections joined into one query, so it returns every row of the first once for each row of the second.

- **Labels:** performance, persistence
- **Allowed form:** Load the collections with `selectinload`, one query each: `select(Order).options(selectinload(Order.lines), selectinload(Order.payments))`; one `joinedload` of a collection next to to-one relations stays one row per child. An exception fits only when both collections are known to stay small.
- **Exception:** If this is intended, add `{"rule":"multiple-collection-joins","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `JpaMultipleCollectionFetch`](java-pmd-nitpicker.md#pmd-jpamultiplecollectionfetch), [TypeScript and JavaScript counterpart `nitpicker/no-multiple-collection-joins`](typescript-nitpicker.md#eslint-nitpicker-no-multiple-collection-joins)

<a id="python-rules-mutating-method-in-domain"></a>

### `python-rules/mutating-method-in-domain`

`<name>` changes a value the domain function was given.

- **Labels:** maintainability
- **Allowed form:** Domain code builds new values: use a comprehension or an unpacking (`[*items, item]`, `[x for x in items if x]`, `{**table, key: value}`, `sorted(items)`), or copy the argument first (`items = list(items)`) when the function needs a working copy. A list or dict created and filled in the same function is fine.
- **Exception:** If this is intended, add `{"rule":"mutating-method-in-domain","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `MutatingMethodInDomain`](java-nitpicker.md#pmd-mutatingmethodindomain), [TypeScript and JavaScript counterpart `nitpicker/no-mutating-method-in-domain`](typescript-nitpicker.md#eslint-nitpicker-no-mutating-method-in-domain), [Go counterpart `go-rules/mutating-method-in-domain`](go-nitpicker.md#go-rules-mutating-method-in-domain)

<a id="python-rules-nan-only-guard"></a>

### `python-rules/nan-only-guard`

`math.isnan(<name>)` is the only check on a parsed float, but `inf` and `-inf` pass it.

- **Labels:** bug
- **Allowed form:** Check `math.isfinite(value)`, which rejects NaN and both infinities; or add a range check of the value. An exception fits only when infinity is a valid value here.
- **Exception:** If this is intended, add `{"rule":"nan-only-guard","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `NanOnlyGuard`](java-nitpicker.md#pmd-nanonlyguard), [TypeScript and JavaScript counterpart `nitpicker/no-nan-only-check`](typescript-nitpicker.md#eslint-nitpicker-no-nan-only-check), [Go counterpart `go-rules/nan-only-guard`](go-nitpicker.md#go-rules-nan-only-guard)

<a id="python-rules-negative-wait-in-test"></a>

### `python-rules/negative-wait-in-test`

`<name>` proves that nothing happens by waiting out its timeout, so the test is slow and depends on the delay.

- **Labels:** tests
- **Allowed form:** Check the state at once (`assert not event.is_set()`, `assert queue.empty()`), or control the clock or scheduler the code waits on, move it past the delay and assert right away.
- **Exception:** If this is intended, add `{"rule":"negative-wait-in-test","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-network-in-test"></a>

### `python-rules/network-in-test`

`<name>` reaches the network in a unit test.

- **Labels:** tests
- **Allowed form:** Replace the network with a fake: patch the client with `monkeypatch`, use `responses` or `respx`, or move the test to an `integration/` folder.
- **Exception:** If this is intended, add `{"rule":"network-in-test","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-no-inline-suppression"></a>

### `python-rules/no-inline-suppression`

Inline suppression `# <name>`.

- **Labels:** maintainability
- **Allowed form:** Remove the comment and fix the code.
- **Exception:** If this is intended, add `{"rule":"no-inline-suppression","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-no-type-check"></a>

### `python-rules/no-type-check`

`<name>` is excluded from type checking by `@no_type_check`.

- **Labels:** maintainability
- **Allowed form:** Remove the decorator and annotate the code so the checker can verify it.
- **Exception:** If this is intended, add `{"rule":"no-type-check","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-non-unique-lookup"></a>

### `python-rules/non-unique-lookup`

`<name>()` looks the row up by fields that are not unique.

- **Labels:** bug, persistence
- **Allowed form:** Look up by the primary key, a `unique=True` field, a `OneToOneField` or every field of a `UniqueConstraint` or `unique_together`; when several rows are possible use `filter(...).first()` (and `.filter(a).first() or .filter(b).first()` instead of an `|` of `Q` objects); keep changing JSON, array and text fields in `defaults={...}` instead of the lookup.
- **Exception:** If this is intended, add `{"rule":"non-unique-lookup","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-not-type-checking"></a>

### `python-rules/not-type-checking`

`<name>` hides code from the type checkers.

- **Labels:** maintainability
- **Allowed form:** Put the code in the normal flow; `if TYPE_CHECKING:` is only for imports that annotations need.
- **Exception:** If this is intended, add `{"rule":"not-type-checking","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-null-branch-fall-through"></a>

### `python-rules/null-branch-fall-through`

The null branch handles `<name>` and then falls through to code, which uses `<name>`.

- **Labels:** bug
- **Allowed form:** Add `return` (or an `else`) so the null case is handled once; a branch that only logs and then continues still fails at the later use.
- **Exception:** If this is intended, add `{"rule":"null-branch-fall-through","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `NullBranchFallThrough`](java-nitpicker.md#pmd-nullbranchfallthrough), [TypeScript and JavaScript counterpart `nitpicker/no-null-branch-fall-through`](typescript-nitpicker.md#eslint-nitpicker-no-null-branch-fall-through), [Go counterpart `go-rules/nil-branch-fall-through`](go-nitpicker.md#go-rules-nil-branch-fall-through)

<a id="python-rules-null-valued-input-key"></a>

### `python-rules/null-valued-input-key`

`<name>` falls back to its default only when the key is missing: a key sent with `null` returns `None`, which then reaches code that expects a value.

- **Labels:** bug
- **Allowed form:** Treat a null value like a missing key. Use `body.get("alt") or ""` only when the default is the empty value of the type (`""`, `[]`, `{}`); where `0` or `False` is a valid value, test `value if (value := body.get("n")) is not None else 0`. Replace `"k" in body` by `body.get("k") is not None`. A pydantic model or `TypedDict` that rejects null states it once.
- **Exception:** If this is intended, add `{"rule":"null-valued-input-key","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-nullable-dereference"></a>

### `python-rules/nullable-dereference`

`<name>` can be `None`, and no check before this line rules that out, so the use raises `AttributeError` or `TypeError` on that path.

- **Labels:** bug
- **Allowed form:** Check first: `if value is None: return ...`, `if value is not None:`, `value or default`, `getattr(value, "attr", None)`, or a queryset narrowed with `filter(field__isnull=False)`. For `request.user`, require a signed-in user with `@login_required` or test `request.user.is_authenticated`. Add `django-stubs` (mypy plugin) or `django-types` (pyright) so the type checker sees `null=True` fields and `.first()` as Optional.
- **Exception:** If this is intended, add `{"rule":"nullable-dereference","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-number-truthiness"></a>

### `python-rules/number-truthiness`

`<name>` is a number, zero duration or queryset tested for truth, so `0` or an empty value reads as false or missing.

- **Labels:** bug
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Allowed form:** Compare the number: `count > 0`, `count != 0`, `index != -1`; test an optional value with `count is not None`, and default it with `count if count is not None else DEFAULT`; ask a queryset `qs.exists()` and a collection `len(items) > 0` when emptiness is meant. An exception fits only when `0` or an empty value must take the same path as a missing value.
- **Exception:** If this is intended, add `{"rule":"number-truthiness","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-orm-query-logging"></a>

### `python-rules/orm-query-logging`

`<name>` logs every SQL query: the logs fill with personal data and bound values, and every query pays for the log line.

- **Labels:** security, persistence
- **Allowed form:** Leave `echo` and the query loggers off and log slow queries instead: time queries with SQLAlchemy `before_cursor_execute`/`after_cursor_execute` events and log only the slow ones, or use the database's own slow-query log (`log_min_duration_statement` in PostgreSQL). A value switched on by an environment check (`echo=os.environ.get("ENV") != "production"`) still logs in every other environment. A local debugging script takes an exception.
- **Exception:** If this is intended, add `{"rule":"orm-query-logging","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Spring counterpart `spring/unsafe-diagnostics`](java-nitpicker.md#spring-unsafe-diagnostics)

<a id="python-rules-orm-schema-sync"></a>

### `python-rules/orm-schema-sync`

`<name>` lets the ORM create, alter or drop tables when the application runs, so a deploy can drop columns and their data and the schema drifts from the migrations.

- **Labels:** reliability, persistence
- **Allowed form:** Change the schema with migrations instead: Alembic (`alembic upgrade head` in the deploy step), Django migrations, or Aerich for Tortoise; create tables in test fixtures, not in the application. An environment check around the call (`if settings.DEBUG:`) still changes the schema in every other environment. A local script outside the application, such as a seed, takes an exception.
- **Exception:** If this is intended, add `{"rule":"orm-schema-sync","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Spring counterpart `spring/ddl-auto`](java-nitpicker.md#spring-ddl-auto)

<a id="python-rules-override-without-super"></a>

### `python-rules/override-without-super`

`<name>` replaces `.<name>` without calling `super().<name>`: what the base member keeps (shared state, registration, saving or validation) is skipped, while the other overrides of it in this project and the contract of the base build on it.

- **Labels:** bug
- **Allowed form:** Call the base member and combine its result with yours: `return super().available and self.coordinator.last_update_success` for a property, `super().save(*args, **kwargs)` for a method (and `super().setUp()` in a test fixture). An exception fits only when this class intentionally replaces the base behaviour.
- **Exception:** If this is intended, add `{"rule":"override-without-super","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-pair-split-drops-rest"></a>

### `python-rules/pair-split-drops-rest`

`<name>` splits on every separator and keeps the second part, which silently drops everything after the next separator (a URL, a message with several colons, base64 padding).

- **Labels:** bug
- **Allowed form:** Split once: `key, _, value = text.partition(":")` or `text.split(":", 1)`; or reject any other part count (`key, value = text.split(":")` raises on a third part).
- **Exception:** If this is intended, add `{"rule":"pair-split-drops-rest","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `PairSplitDropsRest`](java-pmd-nitpicker.md#pmd-pairsplitdropsrest), [TypeScript and JavaScript counterpart `nitpicker/no-truncating-pair-split`](typescript-nitpicker.md#eslint-nitpicker-no-truncating-pair-split), [Go counterpart `go-rules/pair-split-drops-rest`](go-nitpicker.md#go-rules-pair-split-drops-rest)

<a id="python-rules-parameter-mutation"></a>

### `python-rules/parameter-mutation`

`<name>` changes the argument the caller passed in.

- **Labels:** maintainability
- **Allowed form:** Build and return a new value (`[*items, item]`, `{**table, key: value}`), or copy the argument first (`items = [*items]`, `copy.deepcopy(items)` when a nested item changes) when the function needs a working copy; do not hand a result back through a parameter.
- **Exception:** If this is intended, add `{"rule":"parameter-mutation","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-parameter-not-forwarded"></a>

### `python-rules/parameter-not-forwarded`

`` leaves `<name>` out of the arguments it returns, so the object rebuilt from them runs without it.

- **Labels:** bug
- **Allowed form:** Pass the parameter on (`super().parse_result(result, partial=partial)`, a `"region_name": self.region_name` entry in `serialize()`), forward everything with `*args, **kwargs`, or drop the parameter from the signature when the override deliberately narrows the base method.
- **Exception:** If this is intended, add `{"rule":"parameter-not-forwarded","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-parenthesised-tuple-argument"></a>

### `python-rules/parenthesised-tuple-argument`

`<name>` is not a tuple, since parentheses without a comma only group the value, so the callee receives the bare value: a string is unpacked character by character, an id is not iterable, and a pickle round trip breaks.

- **Labels:** bug
- **Allowed form:** Write the one-element tuple with a trailing comma (`args=(self.pk,)`, `cursor.execute(sql, (value,))`), or pass a list (`[value]`) or a name that holds a tuple.
- **Exception:** If this is intended, add `{"rule":"parenthesised-tuple-argument","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-patch-misses-lookup"></a>

### `python-rules/patch-misses-lookup`

`<name>` is patched where it is defined, not where the code looks it up.

- **Labels:** tests
- **Allowed form:** Patch the name in the module that looks it up (`patch("shop.checkout.send")` after `from shop.mailer import send` in `shop.checkout`), or have that module import the module (`from shop import mailer`, then `mailer.send(...)`).
- **Exception:** If this is intended, add `{"rule":"patch-misses-lookup","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-pattern-translation"></a>

### `python-rules/pattern-translation`

`<name>` is turned into a regular expression by `replace` calls that leave the target's metacharacters unescaped.

- **Labels:** bug, security
- **Allowed form:** Escape the value for the target language first (`re.escape(value)`, or `%`, `_` and the escape character for `LIKE`) and restore the wildcards from their escaped form (`\*` to `.*`), tokenise the pattern and map each token, or use `fnmatch.translate`. A `.` in a configured glob then matches only a dot.
- **Exception:** If this is intended, add `{"rule":"pattern-translation","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `PatternTranslation`](java-nitpicker.md#pmd-patterntranslation), [TypeScript and JavaScript counterpart `nitpicker/no-unescaped-pattern-translation`](typescript-nitpicker.md#eslint-nitpicker-no-unescaped-pattern-translation), [Go counterpart `go-rules/pattern-translation`](go-nitpicker.md#go-rules-pattern-translation)

<a id="python-rules-pending-unsettled-on-close"></a>

### `python-rules/pending-unsettled-on-close`

`<name>()` clears the futures kept for pending requests without failing them, so every caller still awaiting one waits forever.

- **Labels:** bug, async
- **Allowed form:** In the close method, fail every pending future and then clear the dict: `for future in self._pending.values(): future.set_exception(ConnectionError("closed"))` (or `future.cancel()`), or hand the dict to a helper that does. An exception fits only when the futures are failed elsewhere before the object closes.
- **Exception:** If this is intended, add `{"rule":"pending-unsettled-on-close","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-per-item-cache-growth"></a>

### `python-rules/per-item-cache-growth`

`<name>` gets one entry per item of a loop, is read back only for the same item and is never emptied, so it grows with the number of items instead of staying at the size of one (it matters when the loop is long and the cached value is large).

- **Labels:** performance
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Allowed form:** Keep the value in a local of the loop body, or `pop` the entry when the item is done. A cache meant to serve later calls needs a size bound (`functools.lru_cache(maxsize=n)`).
- **Exception:** If this is intended, add `{"rule":"per-item-cache-growth","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `PerItemCacheGrowth`](java-pmd-nitpicker.md#pmd-peritemcachegrowth), [TypeScript and JavaScript counterpart `nitpicker/no-per-item-cache-growth`](typescript-nitpicker.md#eslint-nitpicker-no-per-item-cache-growth)

<a id="python-rules-permission-name-without-app-label"></a>

### `python-rules/permission-name-without-app-label`

`<name>` checks the permission `<codename>` without an app label: Django compares the full `app_label.codename` string, so a bare name never matches a global permission and the check is false for every user.

- **Labels:** bug, security
- **Allowed form:** Write the permission as `app_label.<codename>` (the app label of the model that owns it). A check of an object permission through django-guardian takes the bare codename together with the object.
- **Exception:** If this is intended, add `{"rule":"permission-name-without-app-label","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-precondition-message-names-other-value"></a>

### `python-rules/precondition-message-names-other-value`

The check is on `<name>` but its message names ``, so a failure points at the wrong value, or the value the message names goes through unchecked.

- **Labels:** bug
- **Allowed form:** Check the value the message names, or change the message to name the value that is checked.
- **Exception:** If this is intended, add `{"rule":"precondition-message-names-other-value","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `PreconditionMessageNamesOtherValue`](java-nitpicker.md#pmd-preconditionmessagenamesothervalue), [TypeScript and JavaScript counterpart `nitpicker/no-mismatched-precondition-message`](typescript-nitpicker.md#eslint-nitpicker-no-mismatched-precondition-message), [Go counterpart `go-rules/precondition-message-names-other-value`](go-nitpicker.md#go-rules-precondition-message-names-other-value)

<a id="python-rules-prefix-without-boundary"></a>

### `python-rules/prefix-without-boundary`

`` is a text prefix check on a path, route or package name, so a sibling that only shares the text (`/foo` and `/foobar`) also matches.

- **Labels:** bug, security
- **Allowed form:** Compare whole segments: `x == base or x.startswith(base + "/")`, `host == domain or host.endswith("." + domain)`, `Path.is_relative_to`, or parse the URL and compare `urlsplit(x).hostname`. An exception fits when the prefix is meant as plain text.
- **Exception:** If this is intended, add `{"rule":"prefix-without-boundary","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `AffixWithoutBoundary`](java-nitpicker.md#pmd-affixwithoutboundary), [TypeScript and JavaScript counterpart `nitpicker/no-prefix-without-boundary`](typescript-nitpicker.md#eslint-nitpicker-no-prefix-without-boundary), [Go counterpart `go-rules/prefix-without-boundary`](go-nitpicker.md#go-rules-prefix-without-boundary)

<a id="python-rules-presence-truthiness"></a>

### `python-rules/presence-truthiness`

`<name>` is an optional string, boolean, generic or looked-up value tested for truth, so `''`, `0` or `False` reads as missing, and \<why the falsy value is valid here>.

- **Labels:** bug
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Allowed form:** Test for `None` only: `name is not None`, `name if name is not None else DEFAULT`; for a lookup, `value = table.get(key)` then `value if value is not None else DEFAULT`. An exception fits only when an empty string or `False` must take the same path as a missing value.
- **Exception:** If this is intended, add `{"rule":"presence-truthiness","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-presence-truthiness`](typescript-nitpicker.md#eslint-nitpicker-no-presence-truthiness)

<a id="python-rules-process-env-access"></a>

### `python-rules/process-env-access`

`<name>` reads the process environment outside the composition root.

- **Labels:** maintainability
- **Allowed form:** Read the environment once in the composition root (`main.py`, `settings.py`, a `composition_root/` package) and pass the values in as arguments or a frozen settings dataclass.
- **Exception:** If this is intended, add `{"rule":"process-env-access","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-process-stream-access"></a>

### `python-rules/process-stream-access`

`<name>` reaches a standard stream outside the composition root.

- **Labels:** maintainability
- **Allowed form:** Take a `TextIO` parameter and write with `out.write(...)` or `print(..., file=out)`; the entry point (`main.py`, `cli.py`, a `[project.scripts]` target or the `if __name__ == "__main__":` block) passes `sys.stdout` or `sys.stderr`. For an entry point the gate does not recognize, list its file in `python.entryPoints`.
- **Exception:** If this is intended, add `{"rule":"process-stream-access","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-pydantic-any-field"></a>

### `python-rules/pydantic-any-field`

The pydantic field `<name>` is typed `Any`.

- **Labels:** maintainability
- **Allowed form:** Give the field its real type (`str`, `int`, a nested model, `Literal[...]`) or constrain it with `Field(min_length=1)` so the model validates it.
- **Exception:** If this is intended, add `{"rule":"pydantic-any-field","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-pydantic-boundary"></a>

### `python-rules/pydantic-boundary`

\<name> is imported outside an adapters/ package.

- **Labels:** maintainability
- **Allowed form:** Use pydantic only in an `adapters/` package to parse untrusted input (`Model.model_validate(data)`), and pass frozen dataclasses on from there.
- **Exception:** If this is intended, add `{"rule":"pydantic-boundary","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-pydantic-extra-allow"></a>

### `python-rules/pydantic-extra-allow`

The pydantic model `<name>` accepts unknown fields.

- **Labels:** security
- **Allowed form:** Set `model_config = ConfigDict(extra="forbid")` (or leave the default `ignore`) and declare every field the model needs.
- **Exception:** If this is intended, add `{"rule":"pydantic-extra-allow","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-random-in-domain"></a>

### `python-rules/random-in-domain`

`<name>()` draws randomness in domain code.

- **Labels:** maintainability
- **Allowed form:** Take the value, a `random.Random` or an id factory as a parameter and create it in the composition root.
- **Exception:** If this is intended, add `{"rule":"random-in-domain","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-random-in-test"></a>

### `python-rules/random-in-test`

`<name>()` draws random values in a test.

- **Labels:** tests
- **Allowed form:** Use fixed values, or seed the generator (`random.Random(42)`) and pass it in, so a failure reproduces.
- **Exception:** If this is intended, add `{"rule":"random-in-test","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-read-all-before-pass"></a>

### `python-rules/read-all-before-pass`

Every input is read into `<name>` before the one pass over it, so all of them sit in memory at once and peak memory grows with the number of inputs.

- **Labels:** performance, reliability
- **Allowed form:** Read and handle one input at a time (read, handle and drop each in one loop), use a bounded pool for parallel reads, or keep only what the pass needs from each input.
- **Exception:** If this is intended, add `{"rule":"read-all-before-pass","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `ReadAllBeforePass`](java-pmd-nitpicker.md#pmd-readallbeforepass), [TypeScript and JavaScript counterpart `nitpicker/no-read-all-before-pass`](typescript-nitpicker.md#eslint-nitpicker-no-read-all-before-pass)

<a id="python-rules-real-clock-in-test"></a>

### `python-rules/real-clock-in-test`

`<name>()` reads the real clock in a test.

- **Labels:** tests
- **Allowed form:** Freeze or inject the time: pass a fixed aware `datetime` in (`datetime(2026, 1, 1, tzinfo=timezone.utc)`), use `freezegun` or `time_machine`, or patch the clock with `monkeypatch`.
- **Exception:** If this is intended, add `{"rule":"real-clock-in-test","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-regex-backtracking"></a>

### `python-rules/regex-backtracking`

This `re` pattern has nested or overlapping quantifiers that backtrack super-linearly on some inputs.

- **Labels:** performance, security
- **Allowed form:** See the guide: [Python preset guide](../python-preset.md).
- **Exception:** If this is intended, add `{"rule":"regex-backtracking","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-regex-part-defect"></a>

### `python-rules/regex-part-defect`

A part of this `re` pattern never changes what it matches, does not do what it looks like, or has a shorter form with the same meaning.

- **Labels:** bug
- **Allowed form:** See the guide: [Python preset guide](../python-preset.md).
- **Exception:** If this is intended, add `{"rule":"regex-part-defect","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-regex-unescaped-value"></a>

### `python-rules/regex-unescaped-value`

`<name>` is built into a regex pattern unescaped, so a `.`, `|`, `$` or other metacharacter in it changes what matches.

- **Labels:** bug
- **Allowed form:** Escape the value first (`re.compile(rf"^/{re.escape(name)}/\d+$")`), compare plain text with `in`, `startswith` or `==`, or pass a value that is meant as a whole pattern to `re.compile(pattern)` on its own.
- **Exception:** If this is intended, add `{"rule":"regex-unescaped-value","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-related-writes-without-transaction"></a>

### `python-rules/related-writes-without-transaction`

`<name>` writes with `<write>` and then with `<write>` outside one transaction: a crash or a concurrent request between the writes leaves half-written state.

- **Labels:** reliability, persistence
- **Allowed form:** Run the related writes in one transaction so they commit or roll back together: `with session.begin():` in SQLAlchemy, `with transaction.atomic():` or `@transaction.atomic` in Django.
- **Exception:** If this is intended, add `{"rule":"related-writes-without-transaction","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-remote-call-in-transaction"></a>

### `python-rules/remote-call-in-transaction`

`<name>` makes a remote call while `` holds a database transaction: the connection stays checked out for the remote latency, which can exhaust the pool, and the remote side effect cannot roll back with the transaction.

- **Labels:** reliability, persistence
- **Allowed form:** Make the remote call before the transaction starts or after it commits (`transaction.on_commit(...)` in Django); when the remote side effect must match the transaction outcome, write an outbox row inside the transaction and send it from a worker instead of moving the call without thinking about consistency.
- **Exception:** If this is intended, add `{"rule":"remote-call-in-transaction","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-remote-call-under-lock"></a>

### `python-rules/remote-call-under-lock`

`<name>` makes a remote call while `` is held: every other caller waits for the remote latency, and a slow or hung remote service blocks them all.

- **Labels:** reliability, async
- **Allowed form:** Make the remote call before taking the lock or after releasing it, and keep only the change of the shared state inside; copy the value you need out of the lock first. A fill-once block stays allowed: the call under an `if` that tests the state the block then sets (a token refresh, a cached download), so callers wait for one request instead of each sending their own. When the remote effect must happen exactly once per state change, record it in an outbox row and send it from a worker.
- **Exception:** If this is intended, add `{"rule":"remote-call-under-lock","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-repeated-call"></a>

### `python-rules/repeated-call`

`<name>` runs twice: once to test the result and once more to use it, with nothing in between that could change the answer.

- **Labels:** performance
- **Allowed form:** Keep the first result in a local and use that (`found = lookup(key); if found is not None: ...`).
- **Exception:** If this is intended, add `{"rule":"repeated-call","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `RepeatedCall`](java-pmd-nitpicker.md#pmd-repeatedcall), [TypeScript and JavaScript counterpart `nitpicker/no-repeated-call`](typescript-nitpicker.md#eslint-nitpicker-no-repeated-call)

<a id="python-rules-repeated-string-literal"></a>

### `python-rules/repeated-string-literal`

The string "\<name>" is repeated three times or more.

- **Labels:** maintainability
- **Order:** a broad pattern rule: reports list its findings after those of targeted rules, before style
- **Allowed form:** Name it once as a constant (`PENDING = "pending"`), or as a member of an enum when the strings form a set of states.
- **Exception:** If this is intended, add `{"rule":"repeated-string-literal","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-reset-skipped-on-failure"></a>

### `python-rules/reset-skipped-on-failure`

`<name>`: the undo step is not in a `finally`, so when the code between them raises it never runs and the state stays set for every later call.

- **Labels:** reliability
- **Allowed form:** Put the undo step in `finally`: `token = var.set(value)`, then `try: yield` (or the work) and `finally: var.reset(token)`. In a context manager that holds several undo steps, register each one with `contextlib.ExitStack().callback(...)`, or write a class with `__exit__`.
- **Exception:** If this is intended, add `{"rule":"reset-skipped-on-failure","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-resolver-query-per-parent"></a>

### `python-rules/resolver-query-per-parent`

The resolver `<name>` of `<name>` runs once per parent and sends a database query with `` each time, so a list of N parents costs N queries.

- **Labels:** performance, persistence
- **Allowed form:** Batch the lookup with a DataLoader (`aiodataloader.DataLoader` or `promise.dataloader.DataLoader`) created once per request: the resolver returns `info.context.customer_loader.load(parent.customer_id)`; or read data the parent already carries, or fetch the relation in the query that returns the list (`select_related`, `selectinload`). An exception fits only when the parent list is known to stay tiny.
- **Exception:** If this is intended, add `{"rule":"resolver-query-per-parent","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-retry-in-test"></a>

### `python-rules/retry-in-test`

`<name>` runs a failing test again.

- **Labels:** tests
- **Allowed form:** Remove the retry: a test that passes on a later attempt hides a flaky or racy test. Fix the cause, such as waiting on the condition instead of a fixed delay or isolating shared state.
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** If this is intended, add `{"rule":"retry-in-test","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-retry-without-idempotency"></a>

### `python-rules/retry-without-idempotency`

`<name>` publishes a message without a deduplication id inside `a retry`: when the server accepts the write and the response times out, the retry runs it a second time.

- **Labels:** reliability
- **Allowed form:** Give the message a stable id derived from the request that consumers deduplicate on: `MessageDeduplicationId` for SQS and SNS FIFO, `message_id=` on an AMQP message (`pika.BasicProperties`, `aio_pika.Message`), a `message_id` header on a Kafka record, a `task_id=` derived from the request for Celery (`apply_async(..., task_id=...)`); or write an outbox row in the same transaction and let a relay publish it.
- **Exception:** If this is intended, add `{"rule":"retry-without-idempotency","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-reusable-object-per-call"></a>

### `python-rules/reusable-object-per-call`

`<name>` is built on every call, though it is safe to share once built and costly to build.

- **Labels:** performance
- **Allowed form:** Build it once at module level (`ORDERS = TypeAdapter(list[Order])`), in `__init__`, or in a `functools.cache` factory keyed by what varies.
- **Exception:** If this is intended, add `{"rule":"reusable-object-per-call","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-route-without-auth"></a>

### `python-rules/route-without-auth`

`<name>` is a the framework route handler without the auth requirement that most of the project's handlers declare (`the auth requirement`): callers it was not meant for can reach it.

- **Labels:** security
- **Allowed form:** Declare the requirement the other handlers use (`the auth requirement`), at the handler, on its router or view base class. A route that is public on purpose (login, health, webhook) belongs in an exception with that reason.
- **Exception:** If this is intended, add `{"rule":"route-without-auth","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-row-for-existence"></a>

### `python-rules/row-for-existence`

`<name>` rows are loaded only to test whether one exists, when an existence query answers it.

- **Labels:** performance, persistence
- **Allowed form:** Ask the database: `Model.objects.filter(...).exists()` stops at the first row and loads none. An exception fits only when the loaded row is needed for more than the test.
- **Exception:** If this is intended, add `{"rule":"row-for-existence","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-row-for-one-column"></a>

### `python-rules/row-for-one-column`

`<name>` rows are loaded whole only to read `<column>` from each, when the query can return just that column.

- **Labels:** performance, persistence
- **Allowed form:** Ask for the column: `User.objects.filter(...).values_list("email", flat=True)` (or `.only("email")` when the model is needed). An exception fits only for a small fixed lookup table that is meant to be loaded whole.
- **Exception:** If this is intended, add `{"rule":"row-for-one-column","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-secret-in-log"></a>

### `python-rules/secret-in-log`

`<name>` is a secret and is passed to a log call.

- **Labels:** security
- **Allowed form:** Log that it is set (`logger.info("token set: %s", token is not None)`) or a masked tail, never the value.
- **Exception:** If this is intended, add `{"rule":"secret-in-log","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-self-recursion"></a>

### `python-rules/self-recursion`

`<name>` calls itself, and a walk over input of unknown depth overflows the stack with RecursionError.

- **Labels:** reliability, maintainability
- **Allowed form:** Retry or poll: loop with `for attempt in range(attempts)`. Tree walk (directories, AST, JSON): loop over a worklist, extending it with each node's children (`for node in pending: pending.extend(children)`). Flat data: a comprehension, `map` or `itertools.chain.from_iterable`. An exception fits only when the recursion is bounded and deliberate.
- **Exception:** If this is intended, add `{"rule":"self-recursion","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `SelfRecursion`](java-nitpicker.md#pmd-selfrecursion), [TypeScript and JavaScript counterpart `nitpicker/no-self-recursion`](typescript-nitpicker.md#eslint-nitpicker-no-self-recursion), [Go counterpart `go-rules/self-recursion`](go-nitpicker.md#go-rules-self-recursion)

<a id="python-rules-serializer-fields-omitted"></a>

### `python-rules/serializer-fields-omitted`

`<serializer>` leaves out `<name>`, which most other serializers of `<model>` expose, so clients that read this endpoint miss the value or a field was dropped by accident.

- **Labels:** maintainability, persistence
- **Allowed form:** Add the field to `Meta.fields`; when the omission is intended, name the serializer as a variant (`BriefDeviceSerializer`, `NestedDeviceSerializer`, `DeviceWriteSerializer`) or use `exclude` to show the intent.
- **Exception:** If this is intended, add `{"rule":"serializer-fields-omitted","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-serializer-null-mismatch"></a>

### `python-rules/serializer-null-mismatch`

`<name>` reads a nullable value of `<model>` without `allow_null=True`, so a row with no value fails serialization or is published as non-null and typed clients crash on the null.

- **Labels:** bug, persistence
- **Allowed form:** Declare what the model allows: `allow_null=True` on a field over a `null=True` column or a reverse one-to-one relation (`GroupSerializer(source="group", read_only=True, allow_null=True)`), `required=False` for a blank column or one with a default, and for a method field either an `Optional` return annotation or `@extend_schema_field(...)` with `allow_null=True`.
- **Exception:** If this is intended, add `{"rule":"serializer-null-mismatch","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-server-or-container-per-test"></a>

### `python-rules/server-or-container-per-test`

`<name>()` starts a container, server, process or git repository for each test.

- **Labels:** tests, performance
- **Allowed form:** Start it once: a `scope="session"` or `scope="module"` fixture that resets its state between tests, or `setup_class`/`setUpClass`. Or test the logic against an in-memory implementation and keep the real transport for transport tests. An exception fits only when each test needs a fresh instance.
- **Exception:** If this is intended, add `{"rule":"server-or-container-per-test","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-service-locator-lookup"></a>

### `python-rules/service-locator-lookup`

`<name>` looks a service up in a dependency-injection container, which hides what this code needs and fails only when it runs, if the registration is missing.

- **Labels:** maintainability
- **Allowed form:** Take the dependency as an argument typed with the narrow protocol the code needs, and resolve it once in the composition root (`main.py`, a `composition_root/` package, a `create_app` factory, or a file listed in "layout.entryPoints"). `@inject` with `Provide[...]` is the allowed wiring, and a lookup in an `injector.Module` or `Provider` or inside a registration factory (`di[Mailer] = lambda di: Mailer(di[Config])`, `container.register(Mailer, factory=make_mailer)`) is composition code.
- **Exception:** If this is intended, add `{"rule":"service-locator-lookup","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-shared-state-mutation"></a>

### `python-rules/shared-state-mutation`

`<name>` is a module-level collection that `the receiver` keeps by reference and then changes, so the shared default changes for every other user.

- **Labels:** bug
- **Allowed form:** Hand over a copy (`copy.deepcopy(DEFAULTS)`, or `dict(DEFAULTS)` when the values are not nested) and keep shared defaults read-only (`MappingProxyType`, a tuple or a `frozenset`). A cached function returns a tuple, a `frozenset` or a `MappingProxyType`, or the caller copies the result before changing it.
- **Exception:** If this is intended, add `{"rule":"shared-state-mutation","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-shared-test-state"></a>

### `python-rules/shared-test-state`

A test changes `<name>`, which every test of the module or class shares, so the tests depend on the order they run in.

- **Labels:** tests
- **Allowed form:** Build the state in the test or in a function-scoped fixture, or reset it before every test: `.clear()` or reassign it in an `autouse` fixture, `setup_method` or `setUp`. State built once in a session or module fixture is fine while the tests only read it.
- **Exception:** If this is intended, add `{"rule":"shared-test-state","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-shell-command"></a>

### `python-rules/shell-command`

`<name>` runs a command through a shell.

- **Labels:** security
- **Allowed form:** Run the program directly with the arguments as a list and leave the shell out: `subprocess.run(["git", "status"], check=True)`; `shell=False` is the default.
- **Fix:** With `nitpicker --fix --rule python-rules/shell-command`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"shell-command","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-signal-receiver-never-connected"></a>

### `python-rules/signal-receiver-never-connected`

`<name>` is a `post_save` receiver in `<module>`, which no other module of the project imports: Django never runs that module, so the receiver is never connected and the signal does nothing.

- **Labels:** bug, persistence
- **Allowed form:** Import the module from `AppConfig.ready()` (`from . import signals`), or move the receivers into a module that the app already imports, such as `models.py`.
- **Exception:** If this is intended, add `{"rule":"signal-receiver-never-connected","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-simpler-boolean-logic"></a>

### `python-rules/simpler-boolean-logic`

Write this boolean logic in its simpler exact form: `<name>`.

- **Labels:** simplification
- **Allowed form:** Drop the `not` and swap what it chose between (`if ready:` first, `b if ready else a`), or negate once: `not (a or b)` for `not a and not b`.
- **Exception:** If this is intended, add `{"rule":"simpler-boolean-logic","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-singular-and-plural-field"></a>

### `python-rules/singular-and-plural-field`

Optional fields `<item>` and `<items>` of `<name` are two ways to pass the same data.

- **Labels:** maintainability
- **Allowed form:** Keep the plural one and pass a single item as a one-element list.
- **Exception:** If this is intended, add `{"rule":"singular-and-plural-field","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-skipped-test-without-reason"></a>

### `python-rules/skipped-test-without-reason`

`<name>` skips a test without a reason.

- **Labels:** tests
- **Allowed form:** Skip on a real condition and give the reason: `@pytest.mark.skipif(sys.platform == "win32", reason="posix only")`, `pytest.importorskip("numpy")` or `if not has_gpu(): pytest.skip("needs a GPU")`; or fix or delete the test.
- **Exception:** If this is intended, add `{"rule":"skipped-test-without-reason","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-sleep-in-test"></a>

### `python-rules/sleep-in-test`

`<name>` waits for real time in a test.

- **Labels:** tests
- **Allowed form:** Control the clock instead of waiting: inject a fake clock or patch `time.sleep` with `monkeypatch`. To wait for a condition, poll it in a loop until a deadline (`while not ready():` with a `time.monotonic()` check and a short sleep) or use the library's wait helper, such as Playwright's `expect(locator).to_be_visible()`.
- **Exception:** If this is intended, add `{"rule":"sleep-in-test","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `FixedSleepInTest`](java-pmd-nitpicker.md#pmd-fixedsleepintest), [TypeScript and JavaScript counterpart `nitpicker/no-fixed-sleep-synchronization`](typescript-nitpicker.md#eslint-nitpicker-no-fixed-sleep-synchronization), [Go counterpart `go-rules/sleep-in-test`](go-nitpicker.md#go-rules-sleep-in-test), [Rust counterpart `no-sleep-before-assertion-in-tests`](rust-nitpicker.md#rust-rules-no-sleep-before-assertion-in-tests)

<a id="python-rules-soft-delete-filter-missing"></a>

### `python-rules/soft-delete-filter-missing`

`<name>` reads `<model>` without the filter on `<column>` that most of the project's `<model>` reads apply (`<column>`): deleted or hidden rows reach the caller.

- **Labels:** bug, persistence
- **Allowed form:** Apply the filter the other reads use (`<column>`) to this query. A query that reads deleted rows on purpose (trash, restore, purge, admin, cleanup) belongs in an exception with that reason.
- **Exception:** If this is intended, add `{"rule":"soft-delete-filter-missing","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-sql-string-formatting"></a>

### `python-rules/sql-string-formatting`

`<name>` runs a query built by formatting a string.

- **Labels:** security, persistence
- **Allowed form:** Pass the values as query parameters: `cursor.execute("SELECT * FROM users WHERE id = %s", (user_id,))`, `session.execute(text("SELECT * FROM users WHERE id = :id"), {"id": user_id})` in SQLAlchemy, `Model.objects.raw("... WHERE id = %s", [user_id])` in Django. Build placeholder lists from placeholders alone (`", ".join(["%s"] * len(ids))`) and optional filters as `conditions.append("name = %s")` joined with `" AND "`. A table or column name comes from a fixed lookup (`COLUMNS[key]` over a dict of constant names), a check against a constant set that stops otherwise (`if column not in ALLOWED: raise ValueError(column)`), a `Literal[...]` or `Enum` value, the schema (`table.name`, `model._meta.db_table`), or a quoting call (`psycopg.sql.Identifier(name)`, `dialect.identifier_preparer.quote(name)`).
- **Exception:** If this is intended, add `{"rule":"sql-string-formatting","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-stale-retry"></a>

### `python-rules/stale-retry`

`<name>` is retried after a `StaleDataError` in a retry loop that never reads the row again, so every attempt sends the same object with the old version and fails the same way, or, after a rollback, the change is lost.

- **Labels:** bug, persistence
- **Allowed form:** Read the row again inside each attempt and apply the change again: `order = session.get(Order, order_id)`, `order.status = "done"`, then `session.commit()`, with `session.rollback()` in the `except StaleDataError` handler. Take the id, not the loaded object, in the retried function; `session.refresh(order)` reloads the version when the change is re-applied after it. An exception fits only when the retry must resend the same object on purpose.
- **Exception:** If this is intended, add `{"rule":"stale-retry","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-status-only-spawn-check"></a>

### `python-rules/status-only-spawn-check`

`<name>` checks a subprocess exit status in a way that treats `None` (still running) or a negative signal exit code (such as `-9` from `SIGKILL`) as success or passes `None` to `sys.exit`.

- **Labels:** bug
- **Allowed form:** Check `returncode is None` before using an unwaited `Popen` or `poll()` result, and compare with `returncode != 0` or `returncode == 0` (or pass `check=True`) so negative signal exits count as failures.
- **Exception:** If this is intended, add `{"rule":"status-only-spawn-check","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-status-only-spawn-check`](typescript-nitpicker.md#eslint-nitpicker-no-status-only-spawn-check)

<a id="python-rules-stderr-as-failure"></a>

### `python-rules/stderr-as-failure`

`<name>` treats any text on standard error of a finished child process as a failure, even though standard error also carries warnings, notices and progress.

- **Labels:** bug
- **Allowed form:** Decide failure by the exit status (`result.returncode != 0` or `check=True`) and keep `result.stderr` for the error message.
- **Exception:** If this is intended, add `{"rule":"stderr-as-failure","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `StderrAsFailure`](java-pmd-nitpicker.md#pmd-stderrasfailure), [TypeScript and JavaScript counterpart `nitpicker/no-stderr-as-failure`](typescript-nitpicker.md#eslint-nitpicker-no-stderr-as-failure)

<a id="python-rules-streamed-rows-collected"></a>

### `python-rules/streamed-rows-collected`

`<name>` holds every row of a streamed query or server-side cursor at once, which is what streaming avoids and what runs out of memory on a large table.

- **Labels:** performance, persistence
- **Allowed form:** Work through a fixed-size batch inside the loop: append, and when `len(batch) >= 500` hand the batch on and `batch.clear()`; hand on the rest once after the loop. An exception fits only for a query that always returns few rows.
- **Exception:** If this is intended, add `{"rule":"streamed-rows-collected","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-stub-beside-source"></a>

### `python-rules/stub-beside-source`

`<name>` sits beside its source and replaces it for the checkers.

- **Labels:** maintainability
- **Allowed form:** Delete the `.pyi` file and annotate the `.py` file itself.
- **Exception:** If this is intended, add `{"rule":"stub-beside-source","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-subprocess-without-timeout"></a>

### `python-rules/subprocess-without-timeout`

`<name>` waits for a child process without a deadline, so a command that never exits hangs this code for good.

- **Labels:** reliability
- **Allowed form:** Pass a timeout: `subprocess.run(args, timeout=30, check=True)`, `process.communicate(timeout=30)` or `process.wait(timeout=30)` (then kill the child on `TimeoutExpired`). Wrap an asyncio wait in `async with asyncio.timeout(30):` or `asyncio.wait_for(process.wait(), 30)`. A program whose purpose is to run the child to completion, such as a build wrapper, takes an exception.
- **Exception:** If this is intended, add `{"rule":"subprocess-without-timeout","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-subtree-search-per-ancestor"></a>

### `python-rules/subtree-search-per-ancestor`

This loop climbs from `node` towards the root and runs `<name>` at every level, so one lookup costs depth times width, and near the root that is the whole tree.

- **Labels:** performance
- **Allowed form:** Check the kind of the level first and search only the levels that can answer, or keep the answer per level in a `dict`.
- **Exception:** If this is intended, add `{"rule":"subtree-search-per-ancestor","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `SubtreeSearchPerAncestor`](java-pmd-nitpicker.md#pmd-subtreesearchperancestor), [TypeScript and JavaScript counterpart `nitpicker/no-subtree-search-per-ancestor`](typescript-nitpicker.md#eslint-nitpicker-no-subtree-search-per-ancestor)

<a id="python-rules-swallowed-exception"></a>

### `python-rules/swallowed-exception`

`<name>` swallows the error: it only logs it or returns a default, and carries on.

- **Labels:** reliability
- **Allowed form:** Re-raise it with its cause (`raise DomainError(...) from error`), return a failure result that carries the error (`return Rejected(str(error))`), or return the errors the function builds along with its result (`return results, errors`); logging alone is not handling. `contextlib.suppress(SpecificError)` ignores one expected error. In a test, use `pytest.raises(SpecificError)` (`self.assertRaises` in unittest).
- **Exception:** If this is intended, add `{"rule":"swallowed-exception","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-swapped-arguments"></a>

### `python-rules/swapped-arguments`

Two arguments are each passed in the slot of the other one's parameter; did you swap them?

- **Labels:** bug
- **Allowed form:** Pass the arguments in the order of the parameters, or pass them by keyword (`_pipe(docs=docs, proc=pipe, kwargs=kwargs)`) when the order is easy to mix up.
- **Exception:** If this is intended, add `{"rule":"swapped-arguments","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-switched-off-test"></a>

### `python-rules/switched-off-test`

`<name>` switches a test off for good.

- **Labels:** tests
- **Allowed form:** Delete the test or make it run. A skip on a real condition is allowed: `@pytest.mark.skipif(sys.platform == "win32", reason="posix only")`, `pytest.importorskip("numpy")` or `@unittest.skipUnless(HAS_DATABASE, "needs the database")`.
- **Exception:** If this is intended, add `{"rule":"switched-off-test","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-task-outlives-resource"></a>

### `python-rules/task-outlives-resource`

`<name>`: the resource closes when its `with` block ends, while the child task can still use it.

- **Labels:** bug, async
- **Allowed form:** Open the resource around the whole task group, or inside the child task.
- **Exception:** If this is intended, add `{"rule":"task-outlives-resource","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-tautological-assert"></a>

### `python-rules/tautological-assert`

`<name>` can never fail.

- **Labels:** tests
- **Allowed form:** Assert on the result of the code under test: `assert total(order) == Decimal("12.50")`.
- **Exception:** If this is intended, add `{"rule":"tautological-assert","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-templated-field-used-in-init"></a>

### `python-rules/templated-field-used-in-init`

`<name>.__init__` uses `<field>`, a template field, before Airflow renders it: until `execute()` the value is still the unrendered `"{{ ... }}"` text, so a check, default or conversion here runs on the template and not on the value the task gets.

- **Labels:** bug
- **Allowed form:** Only assign the parameter in `__init__` (`self.sql_params = sql_params`) and move the validation, default (`params = self.sql_params if self.sql_params is not None else {}`) and conversion into `execute()`, or into a `render_template_fields` override after `super().render_template_fields(...)`.
- **Exception:** If this is intended, add `{"rule":"templated-field-used-in-init","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-test-helper-in-source"></a>

### `python-rules/test-helper-in-source`

`<name>` is test support inside the production source.

- **Labels:** maintainability
- **Allowed form:** Move test helpers and fixtures into the tests folder (`tests/support/`, `conftest.py`) so they do not ship with the package. A library's public `testing` module is allowed when the package `__init__.py` imports it or lists it in `__all__`.
- **Fix:** With `nitpicker --fix --rule python-rules/test-helper-in-source`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"test-helper-in-source","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-test-without-assertion"></a>

### `python-rules/test-without-assertion`

Test `<name>` has no assertion.

- **Labels:** tests
- **Allowed form:** Assert the outcome: `assert result == expected`, `with pytest.raises(SomeError):`, or call one of the assertion helpers the project tests use.
- **Exception:** If this is intended, add `{"rule":"test-without-assertion","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Go counterpart `go-rules/test-without-assertion`](go-nitpicker.md#go-rules-test-without-assertion), [Rust counterpart `no-test-without-assertion`](rust-nitpicker.md#rust-rules-no-test-without-assertion)

<a id="python-rules-time-unit-mismatch"></a>

### `python-rules/time-unit-mismatch`

`payload["exp"]` is in seconds and `time.time() * 1000` is in milliseconds, so the result is off by 1000x.

- **Labels:** bug
- **Allowed form:** See the guide: [Python preset guide](../python-preset.md).
- **Exception:** If this is intended, add `{"rule":"time-unit-mismatch","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-timedelta-seconds-as-total"></a>

### `python-rules/timedelta-seconds-as-total`

`<name>` is only the seconds or microseconds component of a time difference (`seconds` runs from 0 to 86399), and the days are in `.days`, so an age or lifetime past one day reads as a small number.

- **Labels:** bug
- **Allowed form:** Use the full duration: `(now - start).total_seconds()`. When the parts are meant, write them out: `delta.days * 86400 + delta.seconds`.
- **Exception:** If this is intended, add `{"rule":"timedelta-seconds-as-total","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-timeout-abandons-operation"></a>

### `python-rules/timeout-abandons-operation`

`<name>` returns as soon as the first task finishes, but the tasks still pending keep running: nothing cancels, awaits or hands them on.

- **Labels:** reliability, async
- **Allowed form:** Cancel what is still pending (`for task in pending: task.cancel()`, then `await asyncio.gather(*pending, return_exceptions=True)`) or hand the set to an owner that does; or bound the work with `asyncio.wait_for(task, timeout)`, `async with asyncio.timeout(seconds):` or a `TaskGroup`, which cancel it.
- **Exception:** If this is intended, add `{"rule":"timeout-abandons-operation","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-timeout-scope-path-without-checkpoint"></a>

### `python-rules/timeout-scope-path-without-checkpoint`

`<name>` has a path that runs `` without reaching a checkpoint (an `await` that suspends, `async with` or `async for`), so its timeout or cancellation cannot interrupt that path.

- **Labels:** bug, async
- **Allowed form:** Reach a checkpoint on every path through the scope: await the slow work (`await asyncio.to_thread(work)`, `await trio.to_thread.run_sync(work)`, `await anyio.to_thread.run_sync(work)`), or add an explicit checkpoint before it (`await asyncio.sleep(0)`, `await trio.lowlevel.checkpoint()`, `await anyio.lowlevel.checkpoint()`), or move the checkpoint-free path out of the scope. A scope with no checkpoint at all is reported by Ruff ASYNC100.
- **Exception:** If this is intended, add `{"rule":"timeout-scope-path-without-checkpoint","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-tls-verification-off"></a>

### `python-rules/tls-verification-off`

`<name>` turns off TLS certificate verification, or lets the environment turn it off.

- **Labels:** security
- **Allowed form:** Keep verification on in every environment and trust the certificate authority instead: `requests.get(url, verify="/etc/ssl/private-ca.pem", timeout=10)`, `ssl.create_default_context(cafile=ca_path)`, `tlsCAFile=ca_path` for MongoDB, or `REQUESTS_CA_BUNDLE` and `SSL_CERT_FILE` pointing at the bundle. A server that asks for optional client certificates uses `ssl.create_default_context(ssl.Purpose.CLIENT_AUTH)` with `verify_mode = ssl.CERT_OPTIONAL`; a server context that loads its own certificate needs no `verify_mode = ssl.CERT_NONE` line: delete it.
- **Fix:** With `nitpicker --fix --rule python-rules/tls-verification-off`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"tls-verification-off","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-todo-without-issue"></a>

### `python-rules/todo-without-issue`

The task marker `<name>` has no issue.

- **Labels:** style
- **Allowed form:** Name the issue right after the marker (`# TODO(#123): ...`, `# TODO PROJ-123: ...` or a link), or delete the comment and track the work in the issue tracker.
- **Exception:** If this is intended, add `{"rule":"todo-without-issue","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-tri-state-boolean"></a>

### `python-rules/tri-state-boolean`

`<name>` is a boolean that can also be `None`, a third state.

- **Labels:** maintainability
- **Allowed form:** Name the three states with an enum (`class Consent(Enum)` with `GRANTED`, `DENIED` and `UNKNOWN`), or take a keyword-only `bool` with a default (`*, urgent: bool = False`) when `None` only means false. A method that overrides a base class takes `@typing.override` and keeps the base signature.
- **Exception:** If this is intended, add `{"rule":"tri-state-boolean","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-type-cast"></a>

### `python-rules/type-cast`

`<name>` asserts a type without checking the value.

- **Labels:** maintainability
- **Allowed form:** Narrow the value with `isinstance` or `match`, or give it the correct type at its source.
- **Exception:** If this is intended, add `{"rule":"type-cast","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-unanchored-affix-replace"></a>

### `python-rules/unanchored-affix-replace`

`` removes a prefix or URL part with a plain replace, which rewrites the first occurrence anywhere, not the leading part.

- **Labels:** bug
- **Allowed form:** Use `name.removesuffix(".git")` or `path.removeprefix(root)`, or set the field on the parsed URL (`parsed._replace(netloc=...)`).
- **Exception:** If this is intended, add `{"rule":"unanchored-affix-replace","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `AffixRemovedByReplace`](java-nitpicker.md#pmd-affixremovedbyreplace), [TypeScript and JavaScript counterpart `nitpicker/no-unanchored-affix-replace`](typescript-nitpicker.md#eslint-nitpicker-no-unanchored-affix-replace), [Go counterpart `go-rules/unanchored-affix-replace`](go-nitpicker.md#go-rules-unanchored-affix-replace)

<a id="python-rules-unbounded-collection"></a>

### `python-rules/unbounded-collection`

`<name>()` adds to a long-lived collection that nothing removes from or bounds, so memory grows for the life of the process.

- **Labels:** performance, reliability
- **Allowed form:** Remove the entry when its request, session or run ends (`self._sessions.pop(session_id, None)` in a `finally` or the close method), bound the collection (`if len(self._cache) >= limit: ...` before the add, `collections.deque(maxlen=...)` or an LRU cache), or key a `weakref.WeakKeyDictionary` by the object. A registry filled at startup (literal keys, or an `__init__`, `init` or `register` method) is skipped. An exception fits only when the keys are a fixed finite set.
- **Exception:** If this is intended, add `{"rule":"unbounded-collection","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-unbounded-fan-out"></a>

### `python-rules/unbounded-fan-out`

`<name>` starts `<call>` for every element of `<collection>` at once.

- **Labels:** performance, async
- **Allowed form:** A large collection exhausts the remote service's connections or rate limit. Hold one `asyncio.Semaphore(8)` created outside the tasks with `async with limit:` around each call, gather fixed-size slices (`items[i : i + 20]`), or make one batch call when the API has one.
- **Exception:** If this is intended, add `{"rule":"unbounded-fan-out","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-unbounded-query-array"></a>

### `python-rules/unbounded-query-array`

`<name>` is expanded into the statement with one bound parameter per element (an `in_` list, or every column of every row of `insert().values(rows)`): an empty insert fails, a long list makes a slow statement, and PostgreSQL takes at most 65,535 bound parameters with a driver that binds on the server (asyncpg, psycopg 3).

- **Labels:** performance, persistence
- **Allowed form:** Return early when it is empty and split it into chunks (`for part in itertools.batched(ids, 1000):`), or send the whole list as one array parameter (`User.id == any_(bindparam("ids", ids, type_=ARRAY(Integer)))`); for rows, `session.execute(insert(User), rows)` lets SQLAlchemy batch them. An exception fits only a list that its callers bound, such as a request field with a maximum length.
- **Exception:** If this is intended, add `{"rule":"unbounded-query-array","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-unbounded-wait"></a>

### `python-rules/unbounded-wait`

`<name>` waits without a timeout, so a task that never finishes hangs this thread for good.

- **Labels:** reliability
- **Allowed form:** Pass a timeout in seconds: `future.result(timeout=30)`, `concurrent.futures.wait(futures, timeout=30)`, `thread.join(timeout=30)` (then check `is_alive()`). A program whose purpose is to wait for the work to finish, such as a shutdown that joins the worker it just told to stop, takes an exception.
- **Exception:** If this is intended, add `{"rule":"unbounded-wait","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-unchecked-request-conversion"></a>

### `python-rules/unchecked-request-conversion`

`<name>` parses untrusted request, route or header text without catching malformed input, so a bad value raises an unhandled error and turns client input into a 500.

- **Labels:** bug
- **Allowed form:** Catch the conversion error (`try: ... except ValueError:` for `UUID`/`int`/`float`, `except InvalidOperation:` for `Decimal`, `except ValidationError:` for a Django `UUIDField` lookup) and return a 400 response; or use a typed route converter (`<uuid:pk>`, `pk: UUID`, `page: int`), a validated serializer or Pydantic model, or pre-check the text (`.isdigit()`).
- **Exception:** If this is intended, add `{"rule":"unchecked-request-conversion","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-unchecked-response-json"></a>

### `python-rules/unchecked-response-json`

`<name>.json()` is read before `<name>` is checked, so an error page from a proxy or gateway fails as an opaque `ValueError` and the real status is lost.

- **Labels:** bug
- **Allowed form:** Call `raise_for_status()` (or test `status_code` or `ok`) before `.json()`, or read `.text` and parse it inside `try`.
- **Exception:** If this is intended, add `{"rule":"unchecked-response-json","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `UncheckedResponseBody`](java-nitpicker.md#pmd-uncheckedresponsebody), [TypeScript and JavaScript counterpart `nitpicker/no-unchecked-response-json`](typescript-nitpicker.md#eslint-nitpicker-no-unchecked-response-json), [Go counterpart `go-rules/unchecked-response-json`](go-nitpicker.md#go-rules-unchecked-response-json), [Rust counterpart `no-unchecked-response-json`](rust-nitpicker.md#rust-rules-no-unchecked-response-json)

<a id="python-rules-unclosed-inline-resource"></a>

### `python-rules/unclosed-inline-resource`

`<name>` opens a file, socket or connection and uses it in the same expression, so nothing closes it.

- **Labels:** reliability
- **Allowed form:** Open it in a `with` block (`with open(path, encoding="utf-8") as handle: data = json.load(handle)`), or read the whole file with `Path(path).read_text(encoding="utf-8")` or `read_bytes()`. Without `with`, only the garbage collector closes the handle: CPython does it when the last reference goes, PyPy later, an exception that keeps the frame alive holds it open, and Python warns with `ResourceWarning` when warnings are on (`-X dev`, pytest). `contextlib.closing(...)` and `ExitStack.enter_context(...)` also pass.
- **Exception:** If this is intended, add `{"rule":"unclosed-inline-resource","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-uncollected-tests"></a>

### `python-rules/uncollected-tests`

`<name>` defines tests that the test run does not collect.

- **Labels:** tests
- **Allowed form:** Name the file so pytest collects it (`test_*.py` or `*_test.py`), or add its pattern to `python_files` in the pytest configuration.
- **Fix:** With `nitpicker --fix --rule python-rules/uncollected-tests`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"uncollected-tests","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-unescaped-html-value"></a>

### `python-rules/unescaped-html-value`

The value `<name>` goes into an HTML string without escaping.

- **Labels:** bug, security
- **Allowed form:** Escape it first (`html.escape(value)`, `markupsafe.escape(value)`) or build the page with a template engine that escapes, so a `<`, `&` or quote in the value cannot break the markup.
- **Exception:** If this is intended, add `{"rule":"unescaped-html-value","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `UnescapedHtmlValue`](java-nitpicker.md#pmd-unescapedhtmlvalue), [TypeScript and JavaScript counterpart `nitpicker/no-unescaped-html-interpolation`](typescript-nitpicker.md#eslint-nitpicker-no-unescaped-html-interpolation), [Go counterpart `go-rules/unescaped-html-value`](go-nitpicker.md#go-rules-unescaped-html-value)

<a id="python-rules-unformatted-message-placeholder"></a>

### `python-rules/unformatted-message-placeholder`

`<name>` is typed inside a plain string that nothing formats, so the message keeps the braces and loses the value it was meant to show.

- **Labels:** bug, maintainability
- **Allowed form:** Make the string an f-string (`f"Path {url.path} is not supported"`), or format it: `"Path {} bad".format(path)`, `"Path %s bad" % path`.
- **Exception:** If this is intended, add `{"rule":"unformatted-message-placeholder","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-unguarded-option-list"></a>

### `python-rules/unguarded-option-list`

`<name>` builds a process option from a filtered or listed sequence without checking whether it is empty, so an empty list passes an empty value or consumes the next flag.

- **Labels:** bug
- **Allowed form:** Check the list first (`if not dirs: return`) and skip the option or the run when it is empty.
- **Exception:** If this is intended, add `{"rule":"unguarded-option-list","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `UnguardedOptionList`](java-pmd-nitpicker.md#pmd-unguardedoptionlist), [TypeScript and JavaScript counterpart `nitpicker/no-unguarded-option-list`](typescript-nitpicker.md#eslint-nitpicker-no-unguarded-option-list)

<a id="python-rules-unindexed-foreign-key"></a>

### `python-rules/unindexed-foreign-key`

The foreign key `<name>` has no index that starts with it, so every delete of a referenced row and every lookup by it scans the table.

- **Labels:** performance, persistence
- **Allowed form:** Add `index=True` to the column (SQLAlchemy `mapped_column`/`Column`, SQLModel `Field`), an `Index` whose first column is it, or drop `db_index=False` (Django) or list the field first in `Meta.indexes`. Only MySQL indexes a foreign-key column by itself; PostgreSQL, SQL Server and SQLite do not. An exception fits only when the table is known to stay small.
- **Exception:** If this is intended, add `{"rule":"unindexed-foreign-key","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `JpaUnindexedForeignKey`](java-pmd-nitpicker.md#pmd-jpaunindexedforeignkey), [TypeScript and JavaScript counterpart `nitpicker/no-unindexed-foreign-key`](typescript-nitpicker.md#eslint-nitpicker-no-unindexed-foreign-key), [Go counterpart `go-rules/unindexed-foreign-key`](go-nitpicker.md#go-rules-unindexed-foreign-key)

<a id="python-rules-uninjectable-delay"></a>

### `python-rules/uninjectable-delay`

`<name>` waits a module constant that the public function cannot override, so a test must wait it out or fake the clock.

- **Labels:** tests, maintainability
- **Allowed form:** Accept the delay as a parameter with the constant as its default (`def poll(delay=RETRY_DELAY)`), or as a constructor argument kept in a field; an exception fits only when the delay is deliberately fixed.
- **Exception:** If this is intended, add `{"rule":"uninjectable-delay","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `UninjectableDelay`](java-nitpicker.md#pmd-uninjectabledelay), [TypeScript and JavaScript counterpart `nitpicker/no-uninjectable-delay`](typescript-nitpicker.md#eslint-nitpicker-no-uninjectable-delay), [Go counterpart `go-rules/uninjectable-delay`](go-nitpicker.md#go-rules-uninjectable-delay)

<a id="python-rules-unmapped-exception"></a>

### `python-rules/unmapped-exception`

\<name>, and no exception handler maps it to a status, so the client gets a 500.

- **Labels:** reliability
- **Allowed form:** Register a handler for it (`@app.exception_handler(OrderNotFound)` returning a 404) or derive it from `HTTPException` with the status that fits. A handler for `Exception` counts when it checks the class with `isinstance`. An exception fits a class that only signals a server fault.
- **Exception:** If this is intended, add `{"rule":"unmapped-exception","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-unordered-query"></a>

### `python-rules/unordered-query`

`<name>` takes a page of rows (`limit`, `offset`, a queryset slice, SQL `LIMIT`, `OFFSET` or `FETCH`) or builds an `array_agg`/`json_agg` list with no ORDER BY, so which rows come back, and in which order, is up to the database and can change between runs.

- **Labels:** bug, persistence
- **Allowed form:** Order on a unique key, or add a tie-breaker after a non-unique key: `select(User).order_by(User.created.desc(), User.id).limit(20)`, `Order.objects.order_by("-created", "id")[:20]` (or `ordering` in the model's `Meta`), `order by created desc, id` in SQL text, `func.array_agg(aggregate_order_by(t.c.name, t.c.name))` or `ArrayAgg("name", order_by="name")`. `limit(1)` is fine when the query selects only a constant or a count. An exception fits only a query whose rows come back in one order anyway, or a nested list that is a set whose callers never depend on its order.
- **Exception:** If this is intended, add `{"rule":"unordered-query","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-unpaged-listing"></a>

### `python-rules/unpaged-listing`

`` returns one page (1000 keys), and the rest is silently ignored.

- **Labels:** bug
- **Allowed form:** Use `client.get_paginator("list_objects_v2")`, or loop on `NextContinuationToken` and `IsTruncated`; for RediSearch pass `Query(...).paging(offset, count)` and loop until a page comes back short. An existence check passes `MaxKeys=1`.
- **Exception:** If this is intended, add `{"rule":"unpaged-listing","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `UnpagedListing`](java-nitpicker.md#pmd-unpagedlisting), [TypeScript and JavaScript counterpart `nitpicker/no-unpaged-listing`](typescript-nitpicker.md#eslint-nitpicker-no-unpaged-listing), [Go counterpart `go-rules/unpaged-listing`](go-nitpicker.md#go-rules-unpaged-listing)

<a id="python-rules-unresolved-query-field"></a>

### `python-rules/unresolved-query-field`

`<name>` entry `<entry>` is not a field, relation path or annotation of `<model>`, so the request that uses it fails with a `FieldError` or ignores the setting.

- **Labels:** bug, persistence
- **Allowed form:** Name a field of the view or admin model, a `__` path through its relations that ends at a column (`search_fields = ["app__name", "app__slug"]`), or a name the queryset annotates with `.annotate(name=...)`. Search a relation through a text column of the related model, not through the relation itself.
- **Exception:** If this is intended, add `{"rule":"unresolved-query-field","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-unreturned-result"></a>

### `python-rules/unreturned-result`

`<name>` returns a ``, the type this function returns, but the call stands as a statement: its result is dropped and the function goes on or ends without it.

- **Labels:** bug
- **Allowed form:** Return the call (`return helper(...)`), or assign the result and return it later. A call made only for its effect should not hand back the function's own result type.
- **Exception:** If this is intended, add `{"rule":"unreturned-result","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-unsafe-deserialization"></a>

### `python-rules/unsafe-deserialization`

`<name>` can build arbitrary Python objects from the document.

- **Labels:** security
- **Library versions:** `torch` `<2.6.0`: torch.load without weights_only, or with None, unpickles any object in the file (from 2.6 it loads weights only, unless a pickle_module is passed).
- **Allowed form:** Load YAML with `yaml.safe_load(text)`, `yaml.safe_load_all(text)` for several documents, or `Loader=yaml.SafeLoader` (or a subclass of it).
- **Fix:** With `nitpicker --fix --rule python-rules/unsafe-deserialization`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"unsafe-deserialization","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-unsafe-path-join"></a>

### `python-rules/unsafe-path-join`

`<name>()` builds a file path from its input without a containment check.

- **Labels:** security
- **Allowed form:** Resolve the path and check it stays inside the base before using it: `target = (base / name).resolve()`, then `if not target.is_relative_to(base.resolve()): raise ValueError(...)`.
- **Exception:** If this is intended, add `{"rule":"unsafe-path-join","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-unshielded-cleanup-await"></a>

### `python-rules/unshielded-cleanup-await`

`<name>` can be cancelled before the cleanup finishes, so the resource may stay open.

- **Labels:** reliability, async
- **Allowed form:** Run the cleanup in a shielded scope with a deadline: `with trio.CancelScope(deadline=trio.current_time() + 5, shield=True): await resource.aclose()` (`anyio.CancelScope(deadline=anyio.current_time() + 5, shield=True)` in AnyIO; `move_on_after(5, shield=True)` needs Trio 0.27 or later). A shield without a deadline can hang shutdown.
- **Exception:** If this is intended, add `{"rule":"unshielded-cleanup-await","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-unsortable-table-column"></a>

### `python-rules/unsortable-table-column`

The table column `<name>` is sortable by default but shows a value that is not a database column of `<model>` (a property, a generic foreign key or a derived value), so clicking its header raises a `FieldError` or sorts by the wrong thing.

- **Labels:** bug
- **Allowed form:** Turn sorting off for a column that is not a database field: `tables.BooleanColumn(orderable=False)`; or name the real fields it sorts by with `order_by=("label",)`, add an `order_<name>` method to the table, or set `orderable = False` in the table `Meta`.
- **Exception:** If this is intended, add `{"rule":"unsortable-table-column","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-untested-round-trip"></a>

### `python-rules/untested-round-trip`

\<name> turn values into each other, and no test runs one on the output of the other, so a field that one of them drops or garbles goes unnoticed.

- **Labels:** tests
- **Allowed form:** Add a test that calls both on the same value: `assert Order.from_dict(order.to_dict()) == order`, with values that need escaping or mapping (quotes, newlines, non-ASCII, `None` fields).
- **Exception:** If this is intended, add `{"rule":"untested-round-trip","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-untrimmed-request-text"></a>

### `python-rules/untrimmed-request-text`

`<name>` is request text that reaches a lookup without `strip()`, so a padded value finds nothing.

- **Labels:** bug
- **Allowed form:** Strip it before the lookup: `name = name.strip()`, or declare the request model with `model_config = ConfigDict(str_strip_whitespace=True)` (on a shared base model) or `StringConstraints(strip_whitespace=True)` on the field.
- **Exception:** If this is intended, add `{"rule":"untrimmed-request-text","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [TypeScript and JavaScript counterpart `nitpicker/no-untrimmed-request-text`](typescript-nitpicker.md#eslint-nitpicker-no-untrimmed-request-text), [Spring counterpart `untrimmed-request-text`](java-nitpicker.md#spring-untrimmed-request-text), [Go counterpart `go-rules/untrimmed-request-text`](go-nitpicker.md#go-rules-untrimmed-request-text)

<a id="python-rules-unused-option"></a>

### `python-rules/unused-option`

Option \<name> is never set. Remove it, or set it from a real call (tests do not count).

- **Labels:** simplification
- **Allowed form:** See the guide: [Python preset guide](../python-preset.md).
- **Fix:** With `nitpicker --fix --rule python-rules/unused-option`: `--fix` alone skips the rewrite, because it needs a review.
- **Exception:** If this is intended, add `{"rule":"unused-option","paths":["<path>"],"reason":"..."}` to "exceptions" in nitpicker.config.json.

<a id="python-rules-unversioned-orm-entity"></a>

### `python-rules/unversioned-orm-entity`

`<name>` rows are loaded, changed and saved again, but the model has no `version_id_col`, so two requests that update the same row both succeed and the later one silently overwrites the earlier one.

- **Labels:** bug, persistence
- **Allowed form:** Add a version column and name it in the mapper: `version: Mapped[int] = mapped_column(default=1)` with `__mapper_args__ = {"version_id_col": version}`, so SQLAlchemy fails the stale commit with `StaleDataError`. Django has no built-in version column and is not reported. An exception fits only when concurrent writers of the table are ruled out another way, such as `with_for_update()` or a single writer.
- **Exception:** If this is intended, add `{"rule":"unversioned-orm-entity","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `JpaVersion`](java-pmd-nitpicker.md#pmd-jpaversion), [TypeScript and JavaScript counterpart `nitpicker/no-unversioned-orm-entity`](typescript-nitpicker.md#eslint-nitpicker-no-unversioned-orm-entity)

<a id="python-rules-wall-clock-elapsed"></a>

### `python-rules/wall-clock-elapsed`

`<name>` is read from the wall clock and only used to measure elapsed time that is compared or recorded.

- **Labels:** bug
- **Allowed form:** Read `time.monotonic()` (or `time.perf_counter()`) for both ends of a duration or a timeout; keep `time.time()` for timestamps that are stored or sent.
- **Exception:** If this is intended, add `{"rule":"wall-clock-elapsed","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `WallClockElapsed`](java-nitpicker.md#pmd-wallclockelapsed), [TypeScript and JavaScript counterpart `nitpicker/no-wall-clock-elapsed`](typescript-nitpicker.md#eslint-nitpicker-no-wall-clock-elapsed), [Go counterpart `go-rules/wall-clock-elapsed`](go-nitpicker.md#go-rules-wall-clock-elapsed)

<a id="python-rules-warning-filter-in-function"></a>

### `python-rules/warning-filter-in-function`

`<name>` changes the warning filters of the whole process from inside a function: with several threads one thread's restore undoes another's filter, so warnings are lost or shown at random, and saving and restoring the filters costs time on every call.

- **Labels:** reliability
- **Allowed form:** Fix the call that warns, or warn with a targeted category (`warnings.warn(message, MyDeprecationWarning, stacklevel=2)`) and let the caller filter it. Set filters once at program start: in `main()`, a `__main__` module, a console-script entry point or `-W` / `PYTHONWARNINGS`. In tests use `pytest.warns` or a `filterwarnings` mark.
- **Exception:** If this is intended, add `{"rule":"warning-filter-in-function","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-weak-assertion"></a>

### `python-rules/weak-assertion`

`<name>` passes for almost any value.

- **Labels:** tests
- **Allowed form:** Assert the exact value, contents or length, or the call arguments: `assert rows == expected`, `m.assert_called_once_with(order_id)`.
- **Exception:** If this is intended, add `{"rule":"weak-assertion","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-weak-hmac"></a>

### `python-rules/weak-hmac`

`<name>` signs with HMAC-MD5, which is no longer approved for message authentication.

- **Labels:** security
- **Allowed form:** Sign with `hmac.new(key, message, hashlib.sha256)` and compare with `hmac.compare_digest`; HMAC-SHA1 is accepted where a protocol fixes it (TOTP, OAuth 1.0a).
- **Exception:** If this is intended, add `{"rule":"weak-hmac","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-rules-work-before-early-exit"></a>

### `python-rules/work-before-early-exit`

`<name>` is worked out before the early exit on the next line, which leaves without reading it, so every call that takes the exit pays for it and throws it away.

- **Labels:** performance
- **Allowed form:** Move the assignment below the early exit; keep it above only if its error must be raised on that path too.
- **Exception:** If this is intended, add `{"rule":"work-before-early-exit","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `WorkBeforeEarlyExit`](java-pmd-nitpicker.md#pmd-workbeforeearlyexit), [TypeScript and JavaScript counterpart `nitpicker/no-work-before-early-exit`](typescript-nitpicker.md#eslint-nitpicker-no-work-before-early-exit), [Rust counterpart `no-work-before-early-exit`](rust-nitpicker.md#rust-rules-no-work-before-early-exit)

<a id="python-rules-wrapper-only-timeout"></a>

### `python-rules/wrapper-only-timeout`

This timed subprocess runs through \<name>, so when the timeout fires only the wrapper dies and its child process keeps running in the background.

- **Labels:** bug
- **Allowed form:** Start the target executable directly without a wrapper, or start `Popen` with `start_new_session=True` and kill the whole process group on timeout (`os.killpg(proc.pid, signal.SIGKILL)` on POSIX, `taskkill /T /F` on Windows).
- **Exception:** If this is intended, add `{"rule":"wrapper-only-timeout","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.
- **See also:** [Java and Kotlin counterpart `DestroyLeavesDescendants`](java-pmd-nitpicker.md#pmd-destroyleavesdescendants), [TypeScript and JavaScript counterpart `nitpicker/no-wrapper-only-timeout`](typescript-nitpicker.md#eslint-nitpicker-no-wrapper-only-timeout)

<a id="python-rules-write-outside-transaction"></a>

### `python-rules/write-outside-transaction`

`<name>` writes with `<write>` inside `<transaction>` through a session, connection or database alias that is not the block's: the write is not part of the transaction and commits or rolls back on its own.

- **Labels:** reliability, persistence
- **Allowed form:** Write through the session or connection the block opened (`session.add(...)` inside `with session.begin():`, the same `using=` alias inside `transaction.atomic(using=...)`), or move an independent write out of the block.
- **Exception:** If this is intended, add `{"rule":"write-outside-transaction","paths":["<path>"],"reason":"..."}` to "python.exceptions" in nitpicker.config.json.

<a id="python-no-tests-ran"></a>

### `python/no-tests-ran`

The test run collected no tests.

- **Labels:** tests
- **Why it is on:** Coverage, CRAP and mutation results mean nothing when no test ran.
- **Allowed form:** Keep the project tests, or restore the ones the change removed.
- **Exception:** It has no exception: restore the tests.

<a id="ruff-format-format"></a>

### `ruff-format/format`

A file is not formatted with the formatter of the project.

- **Labels:** style
- **Printed as:** `ruff-format/format` and `black/format`
- **Why it is on:** One layout for every file, so that reviews are about the code and not its formatting.
- **Allowed form:** Format the file with the formatter (`python.formatter`: ruff or black).
- **Fix:** Automatic: `nitpicker --fix` removes the finding.
- **Exception:** It has no exception: format the file.
