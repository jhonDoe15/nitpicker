# The shared one-way rules

Part of the [Python preset guide](../python-preset.md).

These rules bring the Python preset to the rules the TypeScript and Java presets enforce. Each
finding names the allowed form first and ends with the usual exception sentence (`python.exceptions`, or `exceptions` for the shared rules). The
rules marked "script" are `python-rules` findings of `nitpicker_rules.py` (one module per concern
under `languages/python/rules/`: `checks`, `boundary`, `smells`, `honesty`, `concurrency`); the
others are ruff
rules. Rules that are not enforced because they flag idiomatic code with no clean alternative
are listed at the end.

| Concern                                                  | Allowed form                                                                                                                                                                           | Rule                                                                                                                                                                                                                                                                                                                                                                                |
| -------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Logging                                                  | `logger.info("Loaded %s", count)`, `logger.warning`, `logger.exception` (structlog, loguru: see below)                                                                                 | ruff `G001`-`G004`, `G010`, `G101`, `G201`, `G202`, `TRY400`, `TRY401`                                                                                                                                                                                                                                                                                                              |
| Environment                                              | read once in a composition root, pass values in                                                                                                                                        | `process-env-access` (script)                                                                                                                                                                                                                                                                                                                                                       |
| Environment values                                       | a truth test: `if not os.environ.get("X"):`, `os.environ.get("X") or default`                                                                                                          | `env-none-only-check` (script)                                                                                                                                                                                                                                                                                                                                                      |
| Program output                                           | a `TextIO` parameter: `out.write(...)` or `print(..., file=out)`; the entry point passes `sys.stdout`                                                                                  | ruff `T201`, `T203`, `process-stream-access` (script)                                                                                                                                                                                                                                                                                                                               |
| Service lookups                                          | a parameter, resolved once in a composition root                                                                                                                                       | `service-locator-lookup` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Shell                                                    | a list: `subprocess.run(["git", "status"], check=True)`                                                                                                                                | `shell-command` (script), ruff `S602`, `S604`, `S605`, `S609`                                                                                                                                                                                                                                                                                                                       |
| SQL                                                      | parameters: `cursor.execute("select * from t where id = %s", (id,))`; placeholder lists, fixed lookups, `Literal`/`Enum` names, `sql.Identifier`                                       | `sql-string-formatting` (script), ruff `S610`, `S611`                                                                                                                                                                                                                                                                                                                               |
| Path traversal                                           | `target = (base / name).resolve()`, then `target.is_relative_to(base)`                                                                                                                 | `unsafe-path-join` (script)                                                                                                                                                                                                                                                                                                                                                         |
| Magic numbers                                            | a named constant                                                                                                                                                                       | ruff `PLR2004`                                                                                                                                                                                                                                                                                                                                                                      |
| Naming                                                   | PEP 8: `CapWords`, `snake_case`, `UPPER_SNAKE_CASE`, `...Error`                                                                                                                        | ruff `N`                                                                                                                                                                                                                                                                                                                                                                            |
| Boundary                                                 | parse untrusted data once with the project's validator (pydantic by default) in `adapters/`                                                                                            | `handwritten-boundary-guard` (script)                                                                                                                                                                                                                                                                                                                                               |
| Types in the domain                                      | real types, `Protocol`, frozen dataclasses                                                                                                                                             | `any-in-domain`, `pydantic-any-field`, `pydantic-extra-allow` (script)                                                                                                                                                                                                                                                                                                              |
| Feature contracts                                        | a frozen dataclass or a domain type; the session or request stays in an adapter or route handler                                                                                       | `contract-infrastructure-type` (script)                                                                                                                                                                                                                                                                                                                                             |
| Route handlers                                           | a separate schema (a Pydantic model, a frozen dataclass) mapped from the entity                                                                                                        | `handler-entity-type` (script)                                                                                                                                                                                                                                                                                                                                                      |
| Type checking                                            | a concrete type, `Protocol`, `TypeVar`, `ParamSpec`, `object` narrowed with `isinstance`; no `typing.cast`, no `Any`                                                                   | `type-cast`, `explicit-any` (script)                                                                                                                                                                                                                                                                                                                                                |
| Pure domain                                              | clock, ids, random values and results passed in; ports implemented in `adapters/`; no logger or module state                                                                           | `clock-now`, `random-in-domain`, `io-in-domain`, `logger-in-domain`, `module-state-in-domain` (script)                                                                                                                                                                                                                                                                              |
| Module state                                             | state in an object made in the composition root                                                                                                                                        | `module-level-mutable-state` (script), ruff `PLW0602`, `PLW0603`                                                                                                                                                                                                                                                                                                                    |
| Updates across `await`                                   | `delta = await fetch()`, then `self.total += delta`, or one lock around the whole update                                                                                               | `atomic-update-across-await` (script)                                                                                                                                                                                                                                                                                                                                               |
| Lock discipline                                          | take a class's locks in one order, and hold the same lock for every write of an attribute                                                                                              | `lock-order-inversion`, `inconsistent-attribute-locking` (script); see [Lock discipline](../../spec/checks.md#lock-discipline)                                                                                                                                                                                                                                                      |
| Import-time effects                                      | work done in a function the composition root calls, or under `if __name__ == "__main__":`                                                                                              | `import-time-effect` (script)                                                                                                                                                                                                                                                                                                                                                       |
| Risky APIs                                               | JSON instead of pickle or marshal, `copy.deepcopy` to clone, a specific exception class                                                                                                | ruff `S301`, `S302`, `TRY002`, `TRY004`, `TRY201`, `TRY203`                                                                                                                                                                                                                                                                                                                         |
| Deserialization                                          | `yaml.safe_load`, `torch.load(path, weights_only=True)`, `numpy.load` without `allow_pickle`                                                                                           | ruff `S506`, `unsafe-deserialization` (script)                                                                                                                                                                                                                                                                                                                                      |
| Deprecated APIs                                          | the replacement the deprecation notice names                                                                                                                                           | mypy `deprecated`, pyright and basedpyright `reportDeprecated`                                                                                                                                                                                                                                                                                                                      |
| Repeated strings                                         | a constant or enum member                                                                                                                                                              | `repeated-string-literal` (script)                                                                                                                                                                                                                                                                                                                                                  |
| Unused arguments                                         | remove the argument; `@override` on an override; a `_` prefix when a callback signature is fixed                                                                                       | ruff `ARG001`-`ARG005`                                                                                                                                                                                                                                                                                                                                                              |
| Generic names                                            | a name for the job (`price_rounding.py`, `OrderRepository`)                                                                                                                            | `generic-name` (script)                                                                                                                                                                                                                                                                                                                                                             |
| Method aliases                                           | call the target method directly and delete the alias                                                                                                                                   | `forwarding-method-alias` (script)                                                                                                                                                                                                                                                                                                                                                  |
| Secrets                                                  | read from the environment; log only that a secret is set                                                                                                                               | `hardcoded-secret`, `credential-shape`, `secret-in-log` (script)                                                                                                                                                                                                                                                                                                                    |
| Datetimes                                                | a datetime with a zone: `datetime.now(tz=timezone.utc)`, `datetime.fromtimestamp(ts, tz=timezone.utc)`, `%z` when parsing an instant, `date.fromisoformat(text)` for a calendar date   | ruff `DTZ001`-`DTZ007`, `DTZ011`, `DTZ012`, `DTZ901`                                                                                                                                                                                                                                                                                                                                |
| Boolean flags                                            | keyword-only (`def send(message, *, urgent=False)`), two functions or an enum                                                                                                          | `boolean-flag-parameter` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Tri-state booleans                                       | an enum that names the three states, or a keyword-only `bool` with a default (`*, urgent=False`)                                                                                       | `tri-state-boolean` (script)                                                                                                                                                                                                                                                                                                                                                        |
| ORM schema at startup                                    | migrations: Alembic `alembic upgrade head` in the deploy step, Django migrations, Aerich                                                                                               | `orm-schema-sync` (script)                                                                                                                                                                                                                                                                                                                                                          |
| ORM query logging                                        | `echo` and the query loggers off; slow queries logged from cursor events or by the database                                                                                            | `orm-query-logging` (script)                                                                                                                                                                                                                                                                                                                                                        |
| Query rows in memory                                     | `.count()`, `.exists()`, `.filter()`, `.order_by()`, `.aggregate()` (Django); `where`, `order_by`, `func.count`/`func.sum` (SQLAlchemy)                                                | `in-memory-query` (script)                                                                                                                                                                                                                                                                                                                                                          |
| Rows changed in memory                                   | `Model.objects.filter(...).update(...)`, `.delete()` (Django); `update(Model).where(...).values(...)`, `delete(Model).where(...)` (SQLAlchemy)                                         | `in-memory-update` (script)                                                                                                                                                                                                                                                                                                                                                         |
| Whole rows for one column or a yes                       | `values_list("email", flat=True)`, `.exists()` (Django); `select(User.email)`, `select(exists().where(...))` (SQLAlchemy)                                                              | `row-for-one-column`, `row-for-existence` (script)                                                                                                                                                                                                                                                                                                                                  |
| Boolean logic                                            | the printed simpler form: `return a < b`, `if a and b:`, `a != b`, `if ready:` first, `not (a or b)`                                                                                   | `simpler-boolean-logic` (script), ruff `SIM` (below)                                                                                                                                                                                                                                                                                                                                |
| Collection joins                                         | one collection per `joinedload`/`contains_eager` query; the others with `selectinload` or `subqueryload`                                                                               | `multiple-collection-joins` (script)                                                                                                                                                                                                                                                                                                                                                |
| Foreign key indexes                                      | `index=True` on the foreign-key column, an `Index` that starts with it; Django keeps `db_index`                                                                                        | `unindexed-foreign-key` (script)                                                                                                                                                                                                                                                                                                                                                    |
| Defaulting parameters                                    | `limit if limit is not None else DEFAULT_LIMIT`                                                                                                                                        | `falsy-default` (script)                                                                                                                                                                                                                                                                                                                                                            |
| Testing numbers                                          | `count > 0`, `index != -1`, `count is not None`                                                                                                                                        | `number-truthiness` (script)                                                                                                                                                                                                                                                                                                                                                        |
| Path, route and host prefixes                            | `x == base or x.startswith(base + "/")`, `host == domain or host.endswith("." + domain)`                                                                                               | `prefix-without-boundary` (script)                                                                                                                                                                                                                                                                                                                                                  |
| Removing a suffix or prefix                              | `name.removesuffix(".git")`, `path.removeprefix(root)`                                                                                                                                 | `unanchored-affix-replace` (script)                                                                                                                                                                                                                                                                                                                                                 |
| Case-normalized lookups                                  | `{v.lower() for v in values}` when the key is `x.lower()`                                                                                                                              | `case-mismatched-lookup` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Precondition messages                                    | the message names the value that is checked                                                                                                                                            | `precondition-message-names-other-value` (script)                                                                                                                                                                                                                                                                                                                                   |
| Query text built from parts                              | a placeholder after each operator, one value per column, a space before each fragment                                                                                                  | `malformed-query-text` (script)                                                                                                                                                                                                                                                                                                                                                     |
| Listings                                                 | `get_paginator("list_objects_v2")`, a `NextContinuationToken` loop, `Query(...).paging(offset, count)`                                                                                 | `unpaged-listing` (script)                                                                                                                                                                                                                                                                                                                                                          |
| Null branch that continues                               | `if x is None:` then `return` (or `else:`), so the null case is handled once                                                                                                           | `null-branch-fall-through` (script)                                                                                                                                                                                                                                                                                                                                                 |
| Request text in a lookup                                 | `name.strip()` before the lookup, or `ConfigDict(str_strip_whitespace=True)` on a shared base model                                                                                    | `untrimmed-request-text` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Host and port values                                     | `urllib.parse.urlsplit('//' + host)` and its `.hostname` and `.port`, or `ipaddress.ip_address`                                                                                        | `host-port-colon-split` (script)                                                                                                                                                                                                                                                                                                                                                    |
| Lookup keys from joined text                             | a tuple key (`(tenant, name)`), a `NamedTuple` or a frozen dataclass, not `f"{tenant}:{name}"`                                                                                         | `delimited-lookup-key` (script)                                                                                                                                                                                                                                                                                                                                                     |
| Key and value splits                                     | `line.partition(':')` or `line.split(':', 1)`, so the rest of the value is kept                                                                                                        | `pair-split-drops-rest` (script)                                                                                                                                                                                                                                                                                                                                                    |
| Changing an argument                                     | build and return a new value, or copy the argument first                                                                                                                               | `parameter-mutation` (script)                                                                                                                                                                                                                                                                                                                                                       |
| Compatibility shims                                      | change every caller in the same change and delete the old name                                                                                                                         | `compatibility-shim` (script)                                                                                                                                                                                                                                                                                                                                                       |
| Values in regex patterns                                 | `re.escape(value)` inside a pattern, `in`/`startswith`/`==` for plain text, `re.compile(pattern)` with a whole pattern                                                                 | `regex-unescaped-value` (script)                                                                                                                                                                                                                                                                                                                                                    |
| Patterns turned into other patterns                      | `re.escape(value)` first, then restore the wildcards from their escaped form (`\*` to `.*`), or tokenise the pattern                                                                   | `pattern-translation` (script)                                                                                                                                                                                                                                                                                                                                                      |
| Replacement strings from data                            | `re.sub(pattern, lambda _: value, text)`, or escape the backslashes in the value                                                                                                       | `expanding-replacement` (script)                                                                                                                                                                                                                                                                                                                                                    |
| HTML strings from values                                 | `f"<td>{html.escape(name)}</td>"`, or a template engine that escapes                                                                                                                   | `unescaped-html-value` (script)                                                                                                                                                                                                                                                                                                                                                     |
| Regex pattern parts                                      | every part of a literal `re` pattern changes what it matches; the shorter form of the same pattern; no nested or overlapping quantifiers                                               | `regex-part-defect`, `regex-backtracking` (script)                                                                                                                                                                                                                                                                                                                                  |
| Query order                                              | `order_by` on a unique key or with a tie-breaker (`order_by(User.created.desc(), User.id)`) before `limit`, `offset` or a slice; `aggregate_order_by` or `ArrayAgg(..., order_by=...)` | `unordered-query` (script)                                                                                                                                                                                                                                                                                                                                                          |
| Lists in queries                                         | an empty check and fixed-size chunks (`itertools.batched(ids, 1000)`), or one array parameter (`any_(bindparam("ids", ids, type_=ARRAY(Integer)))`)                                    | `unbounded-query-array` (script)                                                                                                                                                                                                                                                                                                                                                    |
| Input or output per item                                 | one batch call or fixed-size chunks; no batch endpoint: a bounded fan-out (`asyncio.Semaphore`, `CapacityLimiter`, `ThreadPoolExecutor(max_workers=n)`)                                | `io-in-loop` (script)                                                                                                                                                                                                                                                                                                                                                               |
| Accumulator copies                                       | `append` in the loop, a comprehension, `itertools.chain.from_iterable`, `dict(pairs)`, `collections.defaultdict`                                                                       | `accumulator-copy` (script), ruff `RUF017` for `sum(lists, [])`                                                                                                                                                                                                                                                                                                                     |
| Lazy relations per item                                  | `select_related`, `prefetch_related`, `selectinload` or `joinedload` in the query that loads the rows                                                                                  | `lazy-relation-in-loop` (script)                                                                                                                                                                                                                                                                                                                                                    |
| Field resolvers per parent                               | a `DataLoader` created once per request (`strawberry.dataloader.DataLoader`, `aiodataloader`); data already on the parent                                                              | `resolver-query-per-parent` (script)                                                                                                                                                                                                                                                                                                                                                |
| Remote calls while holding a connection or lock          | make the call before the transaction or after the commit, or record an outbox row and send it from a worker                                                                            | `remote-call-in-transaction`, `remote-call-under-lock` (script)                                                                                                                                                                                                                                                                                                                     |
| Cache writes inside a transaction                        | write the cache after the commit: `transaction.on_commit(lambda: cache.delete(key))` in Django, after the `session.begin()` block or in an `after_commit` event in SQLAlchemy          | `cache-write-in-transaction` (script)                                                                                                                                                                                                                                                                                                                                               |
| Retried writes                                           | a stable idempotency key, a deduplication or message id (Celery `task_id`), an upsert, or retry only the read                                                                          | `retry-without-idempotency` (script)                                                                                                                                                                                                                                                                                                                                                |
| Retries after a stale row                                | read the row again by id inside each attempt and apply the change again (`session.get(Order, order_id)`, then `commit()`)                                                              | `stale-retry` (script)                                                                                                                                                                                                                                                                                                                                                              |
| Database and message writes                              | an outbox row in the same transaction, sent by a relay                                                                                                                                 | `dual-write-without-outbox` (script)                                                                                                                                                                                                                                                                                                                                                |
| Related writes                                           | one transaction through the block's session; an atomic form or a row lock for a check that decides a write                                                                             | `related-writes-without-transaction`, `write-outside-transaction`, `check-then-write-race` (script)                                                                                                                                                                                                                                                                                 |
| Job items                                                | a `try`/`except` that records the failure around the work of one item, or one task per item (`task.delay(item)`)                                                                       | `job-item-failure-stops-run` (script)                                                                                                                                                                                                                                                                                                                                               |
| Soft-delete filters                                      | the filter or helper the project applies to most reads of the model (`deleted_at__isnull=True`, `.alive()`, a filtering default manager)                                               | `soft-delete-filter-missing` (script)                                                                                                                                                                                                                                                                                                                                               |
| Deleted items in memory                                  | the guard on the flag, the project's helper (`live(items)`) or the narrowed type that the other loops and lookups over the same items use                                              | `deleted-item-filter-missing` (script)                                                                                                                                                                                                                                                                                                                                              |
| Route auth                                               | the auth requirement that at least 90% of the project's handlers declare (`Depends(get_current_user)`, `permission_classes`, `@login_required`)                                        | `route-without-auth` (script)                                                                                                                                                                                                                                                                                                                                                       |
| Shareable objects                                        | build once at module level, in `__init__` or in a `functools.cache` factory                                                                                                            | `reusable-object-per-call` (script)                                                                                                                                                                                                                                                                                                                                                 |
| Lists used as sets                                       | a `set()` (or a `dict` as an ordered set); a `dict` built once for a lookup by key; `min`/`max` instead of `sorted(xs)[0]`                                                             | `list-used-as-set`, `linear-lookup-in-loop` (script), ruff `FURB192`                                                                                                                                                                                                                                                                                                                |
| Streamed rows                                            | a fixed-size batch flushed inside the loop over a streamed query or server-side cursor                                                                                                 | `streamed-rows-collected` (script)                                                                                                                                                                                                                                                                                                                                                  |
| Concurrent remote calls                                  | `asyncio.Semaphore` acquired in the task, or chunks of fixed size, or one batch call                                                                                                   | `unbounded-fan-out` (script)                                                                                                                                                                                                                                                                                                                                                        |
| Cleanup order                                            | `ExitStack` / `AsyncExitStack`, or `try`/`finally`; `gather(..., return_exceptions=True)`                                                                                              |
| Task lifetimes                                           | open the resource around the whole task group, or inside the child; await the task first                                                                                               | `task-outlives-resource` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Trio/AnyIO cleanup                                       | `with trio.CancelScope(deadline=trio.current_time() + 5, shield=True): await resource.aclose()`                                                                                        | `unshielded-cleanup-await` (script)                                                                                                                                                                                                                                                                                                                                                 |
| Files and connections                                    | `with open(path) as handle:`, `Path(path).read_text()`, `contextlib.closing(...)`                                                                                                      | `unclosed-inline-resource` (script), `SIM115`                                                                                                                                                                                                                                                                                                                                       |
| Task markers                                             | `# TODO(#123): ...` with an issue                                                                                                                                                      | `todo-without-issue` (script)                                                                                                                                                                                                                                                                                                                                                       |
| Commented-out code                                       | delete it                                                                                                                                                                              | ruff `ERA001`                                                                                                                                                                                                                                                                                                                                                                       |
| Security sinks                                           | parameterized queries, `sha256`, verified TLS, a timeout, `yaml.safe_load`, `defusedxml`                                                                                               | ruff `S` (see below)                                                                                                                                                                                                                                                                                                                                                                |
| TLS                                                      | verification on in every environment; a CA bundle (`verify=ca_path`, `cafile=`, `tlsCAFile=`)                                                                                          | ruff `S501`, `S323`, `tls-verification-off` (script)                                                                                                                                                                                                                                                                                                                                |
| Signatures                                               | `hmac.new(key, message, hashlib.sha256)`; HMAC-SHA1 where a protocol fixes it                                                                                                          | ruff `S324`, `S303`, `weak-hmac` (script)                                                                                                                                                                                                                                                                                                                                           |
| Timeouts                                                 | `timeout=10` on every request, `urlopen` and plain `requests.Session` call; never `timeout=None`                                                                                       | ruff `S113`, `http-without-timeout` (script)                                                                                                                                                                                                                                                                                                                                        |
| Database deadlines                                       | a statement timeout where the PostgreSQL connection, pool or engine is made (`options="-c statement_timeout=30000"`, `command_timeout=30`)                                             | `client-without-timeout` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Abandoned work                                           | `asyncio.wait_for`, `asyncio.timeout` or a `TaskGroup`; cancel or hand off `pending` after `asyncio.wait(..., timeout=)`                                                               | `timeout-abandons-operation` (script)                                                                                                                                                                                                                                                                                                                                               |
| Child processes                                          | `subprocess.run(args, timeout=30, check=True)`, `communicate(timeout=30)`, asyncio waits in `asyncio.timeout(30)`                                                                      |
| Unbounded waits                                          | `future.result(timeout=30)`, `concurrent.futures.wait(futures, timeout=30)`, `thread.join(timeout=30)`                                                                                 | `unbounded-wait` (script)                                                                                                                                                                                                                                                                                                                                                           |
| Blocking helpers                                         | `await asyncio.to_thread(fetch_profile, url)`, `loop.run_in_executor(None, fetch_profile, url)`, an async client                                                                       | `blocking-helper-in-async` (script; direct calls are ruff `ASYNC210`, `ASYNC220`, `ASYNC221`, `ASYNC222`, `ASYNC251`)                                                                                                                                                                                                                                                               |
| Test honesty                                             | a skip only on a real condition, no sleeping, no tautologies, fixed time and seeded random values, no network, no leaked global state                                                  | ruff `PT`, `skipped-test-without-reason`, `sleep-in-test`, `negative-wait-in-test`, `retry-in-test`, `mocked-subject-in-test`, `mock-without-spec`, `patch-misses-lookup`, `untested-round-trip`, `tautological-assert`, `real-clock-in-test`, `random-in-test`, `network-in-test`, `copied-constant-in-test`, `server-or-container-per-test`, `global-state-leak-in-test` (script) |
| Float checks in tests                                    | `assert total == pytest.approx(0.3)`, `math.isclose`, `assertAlmostEqual`                                                                                                              | `float-equality-in-test` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Test assertions                                          | the exact value, length or call arguments, not a presence, non-empty or called-only check                                                                                              | `weak-assertion` (script)                                                                                                                                                                                                                                                                                                                                                           |
| Test switches                                            | one case per test, asserted outright; a skip only on a real condition; a strict `xfail`                                                                                                | `conditional-assertion-in-test`, `switched-off-test` (script)                                                                                                                                                                                                                                                                                                                       |
| Test layout                                              | tests in files pytest collects; helpers in the tests folder                                                                                                                            | `uncollected-tests`, `test-helper-in-source` (script)                                                                                                                                                                                                                                                                                                                               |
| Concern                                                  | Allowed form                                                                                                                                                                           | Rule                                                                                                                                                                                                                                                                                                                                                                                |
| -------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Logging                                                  | `logger.info("Loaded %s", count)`, `logger.warning`, `logger.exception` (structlog, loguru: see below)                                                                                 | ruff `G001`-`G004`, `G010`, `G101`, `G201`, `G202`, `TRY400`, `TRY401`                                                                                                                                                                                                                                                                                                              |
| Environment                                              | read once in a composition root, pass values in                                                                                                                                        | `process-env-access` (script)                                                                                                                                                                                                                                                                                                                                                       |
| Environment values                                       | a truth test: `if not os.environ.get("X"):`, `os.environ.get("X") or default`                                                                                                          | `env-none-only-check` (script)                                                                                                                                                                                                                                                                                                                                                      |
| Program output                                           | a `TextIO` parameter: `out.write(...)` or `print(..., file=out)`; the entry point passes `sys.stdout`                                                                                  | ruff `T201`, `T203`, `process-stream-access` (script)                                                                                                                                                                                                                                                                                                                               |
| Service lookups                                          | a parameter, resolved once in a composition root                                                                                                                                       | `service-locator-lookup` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Shell                                                    | a list: `subprocess.run(["git", "status"], check=True)`                                                                                                                                | `shell-command` (script), ruff `S602`, `S604`, `S605`, `S609`                                                                                                                                                                                                                                                                                                                       |
| SQL                                                      | parameters: `cursor.execute("select * from t where id = %s", (id,))`; placeholder lists, fixed lookups, `Literal`/`Enum` names, `sql.Identifier`                                       | `sql-string-formatting` (script), ruff `S610`, `S611`                                                                                                                                                                                                                                                                                                                               |
| Path traversal                                           | `target = (base / name).resolve()`, then `target.is_relative_to(base)`                                                                                                                 | `unsafe-path-join` (script)                                                                                                                                                                                                                                                                                                                                                         |
| Magic numbers                                            | a named constant                                                                                                                                                                       | ruff `PLR2004`                                                                                                                                                                                                                                                                                                                                                                      |
| Naming                                                   | PEP 8: `CapWords`, `snake_case`, `UPPER_SNAKE_CASE`, `...Error`                                                                                                                        | ruff `N`                                                                                                                                                                                                                                                                                                                                                                            |
| Boundary                                                 | parse untrusted data once with the project's validator (pydantic by default) in `adapters/`                                                                                            | `handwritten-boundary-guard` (script)                                                                                                                                                                                                                                                                                                                                               |
| Types in the domain                                      | real types, `Protocol`, frozen dataclasses                                                                                                                                             | `any-in-domain`, `pydantic-any-field`, `pydantic-extra-allow` (script)                                                                                                                                                                                                                                                                                                              |
| Feature contracts                                        | a frozen dataclass or a domain type; the session or request stays in an adapter or route handler                                                                                       | `contract-infrastructure-type` (script)                                                                                                                                                                                                                                                                                                                                             |
| Route handlers                                           | a separate schema (a Pydantic model, a frozen dataclass) mapped from the entity                                                                                                        | `handler-entity-type` (script)                                                                                                                                                                                                                                                                                                                                                      |
| Type checking                                            | a concrete type, `Protocol`, `TypeVar`, `ParamSpec`, `object` narrowed with `isinstance`; no `typing.cast`, no `Any`                                                                   | `type-cast`, `explicit-any` (script)                                                                                                                                                                                                                                                                                                                                                |
| Pure domain                                              | clock, ids, random values and results passed in; ports implemented in `adapters/`; no logger or module state                                                                           | `clock-now`, `random-in-domain`, `io-in-domain`, `logger-in-domain`, `module-state-in-domain` (script)                                                                                                                                                                                                                                                                              |
| Module state                                             | state in an object made in the composition root                                                                                                                                        | `module-level-mutable-state` (script), ruff `PLW0602`, `PLW0603`                                                                                                                                                                                                                                                                                                                    |
| Updates across `await`                                   | `delta = await fetch()`, then `self.total += delta`, or one lock around the whole update                                                                                               | `atomic-update-across-await` (script)                                                                                                                                                                                                                                                                                                                                               |
| Lock discipline                                          | take a class's locks in one order, and hold the same lock for every write of an attribute                                                                                              | `lock-order-inversion`, `inconsistent-attribute-locking` (script); see [Lock discipline](../../spec/checks.md#lock-discipline)                                                                                                                                                                                                                                                      |
| Import-time effects                                      | work done in a function the composition root calls, or under `if __name__ == "__main__":`                                                                                              | `import-time-effect` (script)                                                                                                                                                                                                                                                                                                                                                       |
| Risky APIs                                               | JSON instead of pickle or marshal, `copy.deepcopy` to clone, a specific exception class                                                                                                | ruff `S301`, `S302`, `TRY002`, `TRY004`, `TRY201`, `TRY203`                                                                                                                                                                                                                                                                                                                         |
| Deserialization                                          | `yaml.safe_load`, `torch.load(path, weights_only=True)`, `numpy.load` without `allow_pickle`                                                                                           | ruff `S506`, `unsafe-deserialization` (script)                                                                                                                                                                                                                                                                                                                                      |
| Deprecated APIs                                          | the replacement the deprecation notice names                                                                                                                                           | mypy `deprecated`, pyright and basedpyright `reportDeprecated`                                                                                                                                                                                                                                                                                                                      |
| Repeated strings                                         | a constant or enum member                                                                                                                                                              | `repeated-string-literal` (script)                                                                                                                                                                                                                                                                                                                                                  |
| Unused arguments                                         | remove the argument; `@override` on an override; a `_` prefix when a callback signature is fixed                                                                                       | ruff `ARG001`-`ARG005`                                                                                                                                                                                                                                                                                                                                                              |
| Generic names                                            | a name for the job (`price_rounding.py`, `OrderRepository`)                                                                                                                            | `generic-name` (script)                                                                                                                                                                                                                                                                                                                                                             |
| Method aliases                                           | call the target method directly and delete the alias                                                                                                                                   | `forwarding-method-alias` (script)                                                                                                                                                                                                                                                                                                                                                  |
| Secrets                                                  | read from the environment; log only that a secret is set                                                                                                                               | `hardcoded-secret`, `credential-shape`, `secret-in-log` (script)                                                                                                                                                                                                                                                                                                                    |
| Datetimes                                                | a datetime with a zone: `datetime.now(tz=timezone.utc)`, `datetime.fromtimestamp(ts, tz=timezone.utc)`, `%z` when parsing an instant, `date.fromisoformat(text)` for a calendar date   | ruff `DTZ001`-`DTZ007`, `DTZ011`, `DTZ012`, `DTZ901`                                                                                                                                                                                                                                                                                                                                |
| Boolean flags                                            | keyword-only (`def send(message, *, urgent=False)`), two functions or an enum                                                                                                          | `boolean-flag-parameter` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Tri-state booleans                                       | an enum that names the three states, or a keyword-only `bool` with a default (`*, urgent=False`)                                                                                       | `tri-state-boolean` (script)                                                                                                                                                                                                                                                                                                                                                        |
| Argument order                                           | the arguments in the order of the parameters (`_pipe(docs, pipe, kwargs)` for `def _pipe(docs, proc, kwargs)`), or keywords                                                            | `swapped-arguments` (script)                                                                                                                                                                                                                                                                                                                                                        |
| ORM schema at startup                                    | migrations: Alembic `alembic upgrade head` in the deploy step, Django migrations, Aerich                                                                                               | `orm-schema-sync` (script)                                                                                                                                                                                                                                                                                                                                                          |
| ORM query logging                                        | `echo` and the query loggers off; slow queries logged from cursor events or by the database                                                                                            | `orm-query-logging` (script)                                                                                                                                                                                                                                                                                                                                                        |
| Query rows in memory                                     | `.count()`, `.exists()`, `.filter()`, `.order_by()`, `.aggregate()` (Django); `where`, `order_by`, `func.count`/`func.sum` (SQLAlchemy)                                                | `in-memory-query` (script)                                                                                                                                                                                                                                                                                                                                                          |
| Rows changed in memory                                   | `Model.objects.filter(...).update(...)`, `.delete()` (Django); `update(Model).where(...).values(...)`, `delete(Model).where(...)` (SQLAlchemy)                                         | `in-memory-update` (script)                                                                                                                                                                                                                                                                                                                                                         |
| Whole rows for one column or a yes                       | `values_list("email", flat=True)`, `.exists()` (Django); `select(User.email)`, `select(exists().where(...))` (SQLAlchemy)                                                              | `row-for-one-column`, `row-for-existence` (script)                                                                                                                                                                                                                                                                                                                                  |
| Boolean logic                                            | the printed simpler form: `return a < b`, `if a and b:`, `a != b`, `if ready:` first, `not (a or b)`                                                                                   | `simpler-boolean-logic` (script), ruff `SIM` (below)                                                                                                                                                                                                                                                                                                                                |
| Collection joins                                         | one collection per `joinedload`/`contains_eager` query; the others with `selectinload` or `subqueryload`                                                                               | `multiple-collection-joins` (script)                                                                                                                                                                                                                                                                                                                                                |
| Foreign key indexes                                      | `index=True` on the foreign-key column, an `Index` that starts with it; Django keeps `db_index`                                                                                        | `unindexed-foreign-key` (script)                                                                                                                                                                                                                                                                                                                                                    |
| Defaulting parameters                                    | `limit if limit is not None else DEFAULT_LIMIT`                                                                                                                                        | `falsy-default` (script)                                                                                                                                                                                                                                                                                                                                                            |
| Null in input mappings                                   | `body.get("alt") or ""` for an empty default; `v if (v := body.get("n")) is not None else 0` where `0` is valid; `body.get("k") is not None` instead of `"k" in body`                  | `null-valued-input-key` (script)                                                                                                                                                                                                                                                                                                                                                    |
| Missing keys in request and remote data                  | `request.session.get(KEY)` with the missing case handled, a `key in mapping` guard, a `try` that catches `KeyError`                                                                    | `missing-key-subscript` (script)                                                                                                                                                                                                                                                                                                                                                    |
| Testing numbers                                          | `count > 0`, `index != -1`, `count is not None`                                                                                                                                        | `number-truthiness` (script)                                                                                                                                                                                                                                                                                                                                                        |
| Empty sequences                                          | `max(items, default=None)`, `if items:` before `items[0]`, `next(iter(items), None)`, `qs.first()`                                                                                     | `empty-sequence-access` (script)                                                                                                                                                                                                                                                                                                                                                    |
| Duration of a time difference                            | `(now - start).total_seconds()`, `delta.days * 86400 + delta.seconds`                                                                                                                  | `timedelta-seconds-as-total` (script)                                                                                                                                                                                                                                                                                                                                               |
| One-element tuples and log messages                      | `args=(pk,)`, `cursor.execute(sql, (value,))`, `logger.info("Processing %s", item)`                                                                                                    | `parenthesised-tuple-argument`, `message-tuple-argument` (script)                                                                                                                                                                                                                                                                                                                   |
| Null branch that continues                               | `if x is None:` then `return` (or `else:`), so the null case is handled once                                                                                                           | `null-branch-fall-through` (script)                                                                                                                                                                                                                                                                                                                                                 |
| Recursion over unknown depth                             | a `for attempt in range(attempts)` loop for a retry, a loop over a worklist for a tree walk, a comprehension for flat data                                                             |
| Delays tests can set                                     | `def poll(delay=RETRY_DELAY)` with `time.sleep(delay)`                                                                                                                                 | `uninjectable-delay` (script)                                                                                                                                                                                                                                                                                                                                                       |
| Django type plugin                                       | `django-stubs` with its mypy plugin, or `django-types` for pyright, so `null=True` fields and `.first()` are Optional                                                                  | `django-types-missing` (script)                                                                                                                                                                                                                                                                                                                                                     |
| Empty filter condition                                   | `queryset.none()` for the empty case, `pk__in=ids` (an empty list matches nothing), or an explicit emptiness check before the query                                                    | `empty-filter-condition` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Lookups of one row                                       | look up by the primary key, a unique field or every field of a unique constraint; `filter(...).first()` when several rows are possible; changing fields in `defaults={...}`            | `non-unique-lookup` (script)                                                                                                                                                                                                                                                                                                                                                        |
| Nullable values                                          | check before use: `if x is None: return`, `x or default`, `getattr(x, "a", None)`, `filter(field__isnull=False)`; `@login_required` or `is_authenticated` for `request.user`           | `nullable-dereference` (script)                                                                                                                                                                                                                                                                                                                                                     |
| Query settings and filters                               | fields and `__` paths ending at a column: `search_fields = ["app__name"]`; the target model's queryset: `ModelChoiceFilter(queryset=Account.objects.all())`                            | `unresolved-query-field`, `filter-model-mismatch` (script)                                                                                                                                                                                                                                                                                                                          |
| Serializer fields and the model                          | `allow_null=True` for a nullable column, `required=False` for a blank or default one: `GroupSerializer(source="group", read_only=True, allow_null=True)`                               | `serializer-null-mismatch` (script)                                                                                                                                                                                                                                                                                                                                                 |
| Serializer field lists                                   | list the fields the other serializers of the model expose, or name the serializer as a variant (`Brief`, `Nested`)                                                                     | `serializer-fields-omitted` (script)                                                                                                                                                                                                                                                                                                                                                |
| Sortable table columns                                   | `orderable=False`, `order_by=(...)` or an `order_<name>` method for a column that is not a database field: `tables.BooleanColumn(orderable=False)`                                     | `unsortable-table-column` (script)                                                                                                                                                                                                                                                                                                                                                  |
| Results of new-value methods                             | assign or return the result: `query = query.filter(...)`, `expires = expires.replace(microsecond=0)`; unpack the tuple of `delete()` or `get_or_create()` before testing it            | `discarded-new-value` (script)                                                                                                                                                                                                                                                                                                                                                      |
| Results returned by a function                           | `return helper(...)`, or assign the result and return it                                                                                                                               | `unreturned-result` (script)                                                                                                                                                                                                                                                                                                                                                        |
| Placeholders in messages                                 | an f-string, or `.format(...)` or `%` applied to the text, before it goes into an exception, log call or warning                                                                       | `unformatted-message-placeholder`, `exception-format-arguments` (script)                                                                                                                                                                                                                                                                                                            |
| Translated text with placeholders                        | translate the plain text, then format the result with the names it uses: `_("Visit {location}").format(location=place)`                                                                | `gettext-format-mismatch` (script), ruff `INT001`, `INT002`, `INT003`                                                                                                                                                                                                                                                                                                               |
| Request text in a lookup                                 | `name.strip()` before the lookup, or `ConfigDict(str_strip_whitespace=True)` on a shared base model                                                                                    | `untrimmed-request-text` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Changing an argument in domain code                      | a comprehension or unpacking (`[*items, item]`, `sorted(items)`), or copy the argument first                                                                                           | `mutating-method-in-domain` (script)                                                                                                                                                                                                                                                                                                                                                |
| Changing an argument                                     | build and return a new value, or copy the argument first (`copy.deepcopy` for nested items)                                                                                            | `parameter-mutation` (script)                                                                                                                                                                                                                                                                                                                                                       |
| Shared defaults and cached results                       | hand over a copy (`copy.deepcopy(DEFAULTS)`), keep shared defaults read-only (`MappingProxyType`, tuple, `frozenset`), return a tuple from a cached function                           | `shared-state-mutation` (script)                                                                                                                                                                                                                                                                                                                                                    |
| A generator read twice                                   | materialize it once (`items = list(items)`), or take a `Collection` and convert at the boundary                                                                                        | `iterator-read-twice` (script)                                                                                                                                                                                                                                                                                                                                                      |
| Compatibility shims                                      | change every caller in the same change and delete the old name                                                                                                                         | `compatibility-shim` (script)                                                                                                                                                                                                                                                                                                                                                       |
| Values in regex patterns                                 | `re.escape(value)` inside a pattern, `in`/`startswith`/`==` for plain text, `re.compile(pattern)` with a whole pattern                                                                 | `regex-unescaped-value` (script)                                                                                                                                                                                                                                                                                                                                                    |
| Values in LDAP and SCIM filters                          | `escape_filter_chars(value)` (`ldap3.utils.conv`, `ldap.filter`) or `filter_format` inside an LDAP filter; a quoted, escaped value (`json.dumps(value)`) in a SCIM filter              | `filter-unescaped-value` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Regex pattern parts                                      | every part of a literal `re` pattern changes what it matches; the shorter form of the same pattern; no nested or overlapping quantifiers                                               | `regex-part-defect`, `regex-backtracking` (script)                                                                                                                                                                                                                                                                                                                                  |
| Query order                                              | `order_by` on a unique key or with a tie-breaker (`order_by(User.created.desc(), User.id)`) before `limit`, `offset` or a slice; `aggregate_order_by` or `ArrayAgg(..., order_by=...)` | `unordered-query` (script)                                                                                                                                                                                                                                                                                                                                                          |
| Lists in queries                                         | an empty check and fixed-size chunks (`itertools.batched(ids, 1000)`), or one array parameter (`any_(bindparam("ids", ids, type_=ARRAY(Integer)))`)                                    | `unbounded-query-array` (script)                                                                                                                                                                                                                                                                                                                                                    |
| Input or output per item                                 | one batch call or fixed-size chunks; no batch endpoint: a bounded fan-out (`asyncio.Semaphore`, `CapacityLimiter`, `ThreadPoolExecutor(max_workers=n)`)                                | `io-in-loop` (script)                                                                                                                                                                                                                                                                                                                                                               |
| Accumulator copies                                       | `append` in the loop, a comprehension, `itertools.chain.from_iterable`, `dict(pairs)`, `collections.defaultdict`                                                                       | `accumulator-copy` (script), ruff `RUF017` for `sum(lists, [])`                                                                                                                                                                                                                                                                                                                     |
| Lazy relations per item                                  | `select_related`, `prefetch_related`, `selectinload` or `joinedload` in the query that loads the rows                                                                                  | `lazy-relation-in-loop` (script)                                                                                                                                                                                                                                                                                                                                                    |
| Field resolvers per parent                               | a `DataLoader` created once per request (`strawberry.dataloader.DataLoader`, `aiodataloader`); data already on the parent                                                              | `resolver-query-per-parent` (script)                                                                                                                                                                                                                                                                                                                                                |
| Remote calls while holding a connection or lock          | make the call before the transaction or after the commit, or record an outbox row and send it from a worker                                                                            | `remote-call-in-transaction`, `remote-call-under-lock` (script)                                                                                                                                                                                                                                                                                                                     |
| Cache writes inside a transaction                        | write the cache after the commit: `transaction.on_commit(lambda: cache.delete(key))` in Django, after the `session.begin()` block or in an `after_commit` event in SQLAlchemy          | `cache-write-in-transaction` (script)                                                                                                                                                                                                                                                                                                                                               |
| Cache invalidation on delete                             | the same invalidation in a `post_delete` receiver (or one function on `post_save` and `post_delete`); signal receivers in a module that `AppConfig.ready()` or another module imports  | `cache-invalidated-on-save-only`, `signal-receiver-never-connected` (script)                                                                                                                                                                                                                                                                                                        |
| Database alias                                           | pass the alias the function was given: `Model.objects.using(using)`, `instance.save(using=using)`, `transaction.atomic(using=using)`                                                   | `database-alias-not-passed` (script)                                                                                                                                                                                                                                                                                                                                                |
| Templated Airflow fields in `__init__`                   | assign the parameter and nothing else in `__init__`; validate, default and convert in `execute()` or after `render_template_fields`                                                    | `templated-field-used-in-init` (script)                                                                                                                                                                                                                                                                                                                                             |
| DataLoader batch functions                               | one entry per key in the order of the keys: `[by_id.get(key) for key in keys]`, `None` for a key with no row, `[None] * len(keys)` instead of `[]`                                     | `dataloader-batch-result` (script)                                                                                                                                                                                                                                                                                                                                                  |
| Overrides of a base member                               | call the base member (`super().available and ...`, `super().save(...)`, `super().setUp()`) and combine its result with yours                                                           | `override-without-super` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Sync and async twins                                     | the same parameters, early returns, caught exception types and calls on both twins, or one shared implementation the other twin calls                                                  | `async-twin-drift` (script, report-only)                                                                                                                                                                                                                                                                                                                                            |
| Retried writes                                           | a stable idempotency key, a deduplication or message id (Celery `task_id`), an upsert, or retry only the read                                                                          | `retry-without-idempotency` (script)                                                                                                                                                                                                                                                                                                                                                |
| Retries after a stale row                                | read the row again by id inside each attempt and apply the change again (`session.get(Order, order_id)`, then `commit()`)                                                              | `stale-retry` (script)                                                                                                                                                                                                                                                                                                                                                              |
| Database and message writes                              | an outbox row in the same transaction, sent by a relay                                                                                                                                 | `dual-write-without-outbox` (script)                                                                                                                                                                                                                                                                                                                                                |
| Related writes                                           | one transaction through the block's session; an atomic form or a row lock for a check that decides a write                                                                             | `related-writes-without-transaction`, `write-outside-transaction`, `check-then-write-race` (script)                                                                                                                                                                                                                                                                                 |
| Job items                                                | a `try`/`except` that records the failure around the work of one item, or one task per item (`task.delay(item)`)                                                                       | `job-item-failure-stops-run` (script)                                                                                                                                                                                                                                                                                                                                               |
| Soft-delete filters                                      | the filter or helper the project applies to most reads of the model (`deleted_at__isnull=True`, `active=True`, `.alive()`, `.restrict(user, "view")`, a filtering default manager)     | `soft-delete-filter-missing` (script)                                                                                                                                                                                                                                                                                                                                               |
| Deleted items in memory                                  | the guard on the flag, the project's helper (`live(items)`) or the narrowed type that the other loops and lookups over the same items use                                              | `deleted-item-filter-missing` (script)                                                                                                                                                                                                                                                                                                                                              |
| Route auth                                               | the auth requirement that at least 90% of the project's handlers declare (`Depends(get_current_user)`, `permission_classes`, `@login_required`)                                        | `route-without-auth` (script)                                                                                                                                                                                                                                                                                                                                                       |
| Django permission names                                  | the full `app_label.codename` string in `has_perm`, `has_perms`, `permission_required` and `perms_map`                                                                                 | `permission-name-without-app-label` (script)                                                                                                                                                                                                                                                                                                                                        |
| Shareable objects                                        | build once at module level, in `__init__` or in a `functools.cache` factory                                                                                                            | `reusable-object-per-call` (script)                                                                                                                                                                                                                                                                                                                                                 |
| Lists used as sets                                       | a `set()` (or a `dict` as an ordered set); a `dict` built once for a lookup by key; `min`/`max` instead of `sorted(xs)[0]`                                                             | `list-used-as-set`, `linear-lookup-in-loop` (script), ruff `FURB192`                                                                                                                                                                                                                                                                                                                |
| Streamed rows                                            | a fixed-size batch flushed inside the loop over a streamed query or server-side cursor                                                                                                 | `streamed-rows-collected` (script)                                                                                                                                                                                                                                                                                                                                                  |
| Concurrent remote calls                                  | `asyncio.Semaphore` acquired in the task, or chunks of fixed size, or one batch call                                                                                                   | `unbounded-fan-out` (script)                                                                                                                                                                                                                                                                                                                                                        |
| Cleanup order                                            | `ExitStack` / `AsyncExitStack`, or `try`/`finally`; `gather(..., return_exceptions=True)`                                                                                              |
| Resets after a failure                                   | `try:` the work, `finally:` the reset (`var.reset(token)`, restoring the saved value, removing the registration); `ExitStack.callback`; a class with `__exit__`                        | `reset-skipped-on-failure` (script)                                                                                                                                                                                                                                                                                                                                                 |
| Handlers for failed calls                                | list every exception the call raises, or its common base: `except ValueError` for `json.loads` and `request.json()`, `OverflowError` too for `timedelta(**value)` built from input     | `except-misses-raised-exception` (script)                                                                                                                                                                                                                                                                                                                                           |
| Missing external values                                  | `if value is None: raise NotFound(...)` or `return`; `value.name if value else None`; `assert` only for a value the function built                                                     | `assert-on-external-state` (script)                                                                                                                                                                                                                                                                                                                                                 |
| Warning filters                                          | fix the call that warns, or `warnings.warn(msg, Category, stacklevel=2)` and let the caller filter; set filters once at program start                                                  | `warning-filter-in-function` (script)                                                                                                                                                                                                                                                                                                                                               |
| Exit status of a command                                 | `raise SystemExit(1)` or `SystemExit("message")`, `sys.exit(1)`, `click.ClickException`; `subprocess.run(..., check=True)` or `sys.exit(result.returncode)`                            | `exit-status-zero-on-failure` (script)                                                                                                                                                                                                                                                                                                                                              |
| Task lifetimes                                           | open the resource around the whole task group, or inside the child; await the task first                                                                                               | `task-outlives-resource` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Trio/AnyIO cleanup                                       | `with trio.CancelScope(deadline=trio.current_time() + 5, shield=True): await resource.aclose()`                                                                                        | `unshielded-cleanup-await` (script)                                                                                                                                                                                                                                                                                                                                                 |
| Files and connections                                    | `with open(path) as handle:`, `Path(path).read_text()`, `contextlib.closing(...)`                                                                                                      | `unclosed-inline-resource` (script), `SIM115`                                                                                                                                                                                                                                                                                                                                       |
| Task markers                                             | `# TODO(#123): ...` with an issue                                                                                                                                                      | `todo-without-issue` (script)                                                                                                                                                                                                                                                                                                                                                       |
| Commented-out code                                       | delete it                                                                                                                                                                              | ruff `ERA001`                                                                                                                                                                                                                                                                                                                                                                       |
| Security sinks                                           | parameterized queries, `sha256`, verified TLS, a timeout, `yaml.safe_load`, `defusedxml`                                                                                               | ruff `S` (see below)                                                                                                                                                                                                                                                                                                                                                                |
| TLS                                                      | verification on in every environment; a CA bundle (`verify=ca_path`, `cafile=`, `tlsCAFile=`)                                                                                          | ruff `S501`, `S323`, `tls-verification-off` (script)                                                                                                                                                                                                                                                                                                                                |
| Signatures                                               | `hmac.new(key, message, hashlib.sha256)`; HMAC-SHA1 where a protocol fixes it                                                                                                          | ruff `S324`, `S303`, `weak-hmac` (script)                                                                                                                                                                                                                                                                                                                                           |
| Timeouts                                                 | `timeout=10` on every request, `urlopen` and plain `requests.Session` call; never `timeout=None`                                                                                       | ruff `S113`, `http-without-timeout` (script)                                                                                                                                                                                                                                                                                                                                        |
| Database deadlines                                       | a statement timeout where the PostgreSQL connection, pool or engine is made (`options="-c statement_timeout=30000"`, `command_timeout=30`)                                             | `client-without-timeout` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Abandoned work                                           | `asyncio.wait_for`, `asyncio.timeout` or a `TaskGroup`; cancel or hand off `pending` after `asyncio.wait(..., timeout=)`                                                               | `timeout-abandons-operation` (script)                                                                                                                                                                                                                                                                                                                                               |
| Child processes                                          | `subprocess.run(args, timeout=30, check=True)`, `communicate(timeout=30)`, asyncio waits in `asyncio.timeout(30)`                                                                      |
| Unbounded waits                                          | `future.result(timeout=30)`, `concurrent.futures.wait(futures, timeout=30)`, `thread.join(timeout=30)`                                                                                 | `unbounded-wait` (script)                                                                                                                                                                                                                                                                                                                                                           |
| Blocking helpers                                         | `await asyncio.to_thread(fetch_profile, url)`, `loop.run_in_executor(None, fetch_profile, url)`, an async client                                                                       | `blocking-helper-in-async` (script; direct HTTP, subprocess, sleep and file calls are ruff `ASYNC210` to `ASYNC251`; ORM, TLS, lock and `get_event_loop` calls are the rule's)                                                                                                                                                                                                      |
| Test honesty                                             | a skip only on a real condition, no sleeping, no tautologies, fixed time and seeded random values, no network, no leaked global state                                                  | ruff `PT`, `skipped-test-without-reason`, `sleep-in-test`, `negative-wait-in-test`, `retry-in-test`, `mocked-subject-in-test`, `mock-without-spec`, `patch-misses-lookup`, `untested-round-trip`, `tautological-assert`, `real-clock-in-test`, `random-in-test`, `network-in-test`, `copied-constant-in-test`, `server-or-container-per-test`, `global-state-leak-in-test` (script) |
| Float checks in tests                                    | `assert total == pytest.approx(0.3)`, `math.isclose`, `assertAlmostEqual`                                                                                                              | `float-equality-in-test` (script)                                                                                                                                                                                                                                                                                                                                                   |
| Test assertions                                          | the exact value, length or call arguments, not a presence, non-empty or called-only check                                                                                              | `weak-assertion` (script)                                                                                                                                                                                                                                                                                                                                                           |
| Test switches                                            | one case per test, asserted outright; a skip only on a real condition; a strict `xfail`                                                                                                | `conditional-assertion-in-test`, `switched-off-test` (script)                                                                                                                                                                                                                                                                                                                       |
| Test layout                                              | tests in files pytest collects; helpers in the tests folder                                                                                                                            | `uncollected-tests`, `test-helper-in-source` (script)                                                                                                                                                                                                                                                                                                                               |
| A parameter dropped on the way to the base or the callee | pass it on (`super().parse(result, partial=partial)`), or add it to the `serialize()` dict                                                                                             | `parameter-not-forwarded` (script)                                                                                                                                                                                                                                                                                                                                                  |

`type-cast` rejects `typing.cast` (and `typing_extensions.cast`) as a call or as a value
(`partial(cast, int)`); `explicit-any` rejects every explicit `Any` of those modules. Both apply in
source and in tests, as the TypeScript preset bans `as` and `any` in tests too. The finding is named
by what it types: `f(a)`, `f(return)`, `Model.field`, `Alias`, or `cast(str) in f`, so a finding
added above another does not renumber it; one annotation gives one finding however many `Any` it holds
(`dict[str, Any] | list[Any]`), and `cast(Any, value)` is one `type-cast` finding. The allowed forms
are the concrete type, a `Protocol`, a `TypeVar`, a `ParamSpec` for a wrapper's `*args` and `**kwargs`,
and `object` narrowed with `isinstance` or `match` (`dict[str, object]`, `Callable[..., object]`);
untrusted input is parsed once in `adapters/` (the cast message names it when the target is a
container). Both rules take `python.exceptions` entries with paths and a reason. ruff's `ANN401` is
not selected, since `explicit-any` covers the same `Any` in every position.

- An `Any` inside a node that `any-in-domain` or `pydantic-any-field` already reports (the whole
  annotation, also over several lines) is not reported again, so one exception for the first rule
  covers the `explicit-any` on that node too.
- The implementation signature of a function that has `@overload` siblings is not checked: callers
  see the overloads, which are.
- `__getattr__`, `Callable[..., Any]` and test mocks are reported like any other `Any`; write
  `Callable[..., object]` and a typed fake.
- Resolution is lexical and conservative: a reassigned or ambiguous imported name (a comprehension
  variable, a `match` capture, a parameter) is not assumed to refer to typing, while `typing` and
  `typing_extensions` count as the same module (`try: from typing import cast` /
  `except ImportError: from typing_extensions import cast`). Dynamic imports, wildcard imports (ruff
  `F403` bans them), re-exports and arbitrary assignment aliases are not followed.
- Annotation strings are parsed as expressions; `Literal` string values and `Annotated` metadata are
  data, not type references. PEP 695/696 type-parameter bounds and defaults, class keywords and
  subscript targets are read. Unused imports alone do not produce these findings (ruff handles unused
  imports), and standalone `.pyi` stubs are not read.

Details that are decisions rather than the table:

- `contract-infrastructure-type` reads the public face of each feature: its `__init__.py` and the
  modules directly in the feature folder whose names do not start with `_` (`layout.featureRoots`,
  default `**/features`; `layout.sharedRoots`, default `**/shared`). Their public functions, and the
  public methods of their public classes (nested ones included, dunder methods such as `__init__`
  left out), may not take or return a persistence handle (SQLAlchemy and SQLModel `Session`,
  `AsyncSession`, `sessionmaker`, `Engine`, `Connection`, `Query`, `Result`; Django `QuerySet` and
  `Manager`; DB-API connections and cursors of `sqlite3`, `psycopg`, `psycopg2`, `asyncpg`,
  `aiosqlite`, `pymysql` and `MySQLdb`; `pymongo` and `motor` clients, databases and collections;
  peewee, Tortoise and `databases` handles) or a web request or response object (Django, Django REST
  framework, Starlette, FastAPI, Flask, Werkzeug, Quart, aiohttp, Litestar and Sanic requests,
  responses, websockets and uploads). Every name an `__init__.py` imports from a project module
  counts, reported on the import: from an internal module, a public one, or one named for
  infrastructure (`from .repository import open_session` is reported, as `index.ts` re-exports are
  in TypeScript), and `from ._queries import *` brings in the names of `__all__`, or every public
  definition when there is no `__all__`. Annotations are resolved through the imports, string
  annotations and module-level type aliases, also across modules; a name that does not resolve to
  one of those libraries is never reported. The identity is the member and the type's simple name
  (`get_order|persistence|Session`). Left out: a function with a route decorator (`@router.get`,
  `@app.route` in a module that imports a web framework, or a decorator of the web framework itself,
  such as `@api_view` or `@login_required`; `@transaction.atomic` is not one), a class that
  subclasses a web framework type (a Django `View`, a DRF `APIView`) or a data access type (a
  Django `Manager` or `QuerySet`, which own their handles as a repository does), a class named
  `*Repository` or `*Repo`, a parameter FastAPI injects (`= Depends(...)`, `Security(...)`,
  `Annotated[Session, Depends(get_db)]`, or a module-level alias of one such as
  `SessionDep = Annotated[Session, Depends(get_db)]`), modules named `adapter`, `adapters`,
  `infrastructure`, `infra`, `persistence`, `repository`, `repositories`, `db`, `database`,
  `dependencies`, `deps`, `config`, `configuration` or `security` (the Java and Kotlin presets skip
  packages with the same names), and tests. A function whose first parameter is a request (annotated
  as one, or named `request` without an annotation, as a Django view is, in any module) and the
  modules `views`, `routes`, `router`, `routers`, `api`, `endpoints`, `urls` and `middleware` may use
  the web types, but not the persistence ones. Class and dataclass fields are not read, only
  signatures.
- The allowed shapes for the two common layouts. FastAPI: a route handler in `router.py` takes
  `session: SessionDep` and `Depends(...)` values, which are never reported; it passes the session to
  a repository built in `deps.py` or `repository.py` (`OrderRepository(session)`), and the feature's
  `service.py` takes that repository, or a `Protocol` the feature declares for it, and returns
  frozen dataclasses or Pydantic schemas. A `service.py` or `crud.py` function that takes
  `db: Session` is reported: callers in other features would need a session. Django: a view in
  `views.py` may take the request and return a response; queries live in a `Manager` or `QuerySet`
  subclass, a module named for infrastructure or a `_queries.py` module, and the feature's
  `selectors.py` or `services.py` returns lists of frozen dataclasses or model instances, not a
  `QuerySet`, which would let callers run more queries. A unit of work is the same: a function that
  takes an optional `Session` or a transaction to join one is reported; pass a unit-of-work object
  (a class the feature defines, with `commit()` and the repositories it needs) and keep the session
  inside it.
- `handler-entity-type` reads route handlers: functions with a route decorator (`@router.get(...)`,
  `@app.route(...)`, `@api.post(...)` in a module that imports a web framework, or a decorator of the
  framework itself, such as Litestar's `@get` or DRF's `@api_view`), Django function views (a
  module-level function whose first parameter is the request, in a module that imports
  `django.http`, `django.shortcuts` or `django.views`) and the request methods (`get`, `post`, `put`,
  `patch`, `delete`, `head`, `options`, and a ViewSet's `list`, `retrieve`, `create`, `update`,
  `partial_update`, `destroy`) of a class that subclasses a Django, DRF, Flask or other web framework
  view. A parameter, the return annotation, `response_model=` or django-ninja's `response=` that
  names an ORM entity is reported once per handler and entity; parameters FastAPI injects with
  `Depends` or `Security` are left out, and a `response_model=` or `response=` that is not `None`
  replaces the return annotation, which is then not read. A handler without either also has its
  `return` values read, and every handler the first argument of a response it builds
  (`Response(order)`, `JsonResponse(...)`, `jsonify(...)`): an entity class, a chain on it
  (`Order.objects.get(pk=pk)`, but not `.values()`, `.values_list()`, `.count()`, `.exists()` or
  `.aggregate()`), a parameter annotated with one, or a local variable assigned one of those. A
  serializer around the entity (`OrderSerializer(order).data`) is the allowed form. Entities are
  SQLAlchemy mapped classes (a `__tablename__` or `__table__` under a `DeclarativeBase` or
  `declarative_base()` base, and their subclasses), SQLModel classes with `table=True`, and Django,
  Tortoise and peewee models that are not `abstract`, found across the project's modules.
  Imperative mappings (`registry.map_imperatively`, `@registry.mapped`) and entities that come from
  a call the rule cannot type (`return db.get(Order, order_id)`) are not seen.
- `PLR2004` allows the same numbers as the TypeScript `no-magic-numbers` (`-1`, `0`, `1`, `2`, `10`,
  `100`, `1000`): findings for them are dropped after ruff runs (`rules/filters/ruff-allowed-forms.mts`),
  because ruff has no setting for it. Ruff already allows strings and bytes.
- `S602`, `S604` and `S605` with a command that is a plain string literal are dropped too (ruff
  marks them "seems safe"): a fixed command cannot be injected. A command built from a variable or
  an f-string is reported. `S603` and `S607` (a subprocess call at all) and `S606` are not
  selected: running a program with a list of arguments is the allowed form.
- `process-env-access` reports `os.environ`, `os.getenv`, `os.putenv` and the related names (`posix.environ`,
  `dotenv_values`, `getattr(os, "environ")`), also through `from os import environ` and import
  aliases, once per site in every non-test file that is not a composition root. A composition root
  is a file the program starts from or wires together: named `main`, `__main__`, `server`,
  `composition_root`, `manage`, `wsgi`, `asgi`, `cli`, `app`, `application`, `celery`, `bootstrap` or
  `worker`; named like a configuration module (`config`, `settings`, `conf`, `*_config`, `*_settings`,
  `settings_*`); `tasks`, `fabfile`, `noxfile`, `setup` or `conftest` at the top level; in a
  `composition_root`, `settings`, `config` or `conf` folder; an alembic `env.py` (a `script.py.mako`
  beside it); a file that defines `create_app`, `make_app`, `build_app` or a similar factory; a
  module named by a script or plugin entry point of `pyproject.toml` (`[project.scripts]`,
  `[project.entry-points]`, poetry scripts and plugins, flit), `setup.cfg` or `setup.py`; or a file
  matched by `python.entryPoints`.
  Nothing under a `domain` folder is a composition root.
- `branch-in-composition-root` (TypeScript: `nitpicker/no-branch-in-composition-root`) reports a branch in a
  file that only wires the program together: `main.py`, `server.py` or `composition_root.py` in the root
  package (the top-level package, a folder with an `__init__.py` whose parent has none), a file under a
  `composition_root/` folder of it, or a file listed in `python.entryPoints`. Reported: `if`, a
  conditional expression, `match`, `for` and `while` loops, and `or` with a literal, collection or call on
  its right (`settings.get("port") or 3000`), at module level and inside functions. Not reported:
  `if __name__ == "__main__":`, `if TYPE_CHECKING:`, a guard whose body only raises
  (`if url is None: raise RuntimeError("DATABASE_URL is missing")`), `and`/`or` between plain values, and
  `try` statements. Allowed: choose an implementation by configuration through a lookup table
  (`BACKENDS = {"memory": MemoryStore, "redis": RedisStore}` then `BACKENDS[settings.store]()`), and put
  other decisions in a factory of the feature. A branch that belongs in the root needs an exception for
  the rule.
- `managed-resource-outside-composition-root` (TypeScript:
  `nitpicker/no-managed-resource-construction-outside-composition-roots`) reports a call that builds a
  managed resource in a file that is not a composition root: SQLAlchemy `create_engine` and
  `create_async_engine`, `asyncpg.create_pool`, `redis.Redis`, `redis.StrictRedis`, `Redis.from_url` and
  `redis.from_url`, `httpx.Client` and `AsyncClient`, `requests.Session`, `aiohttp.ClientSession`,
  `boto3` and `aioboto3` `client` and `resource`, and `celery.Celery`, also through `from ... import`
  and aliases. Unlike TypeScript, a parameter default is reported too: Python builds it once, when the
  function is defined. A composition root here is a file named for `branch-in-composition-root` above, or any
  file `process-env-access` treats as one (`app.py`, `cli.py`, a file with a main guard, a factory such
  as `create_app`). Tests are skipped. Allowed: build the resource once in the composition root and pass it
  to the code that uses it as a parameter or constructor argument. An exception fits only for a script or
  tool outside the application that owns a short-lived resource.
- `env-none-only-check` reports an environment variable tested only for being missing, which
  counts an empty value as set: `API_URL=` gives `""`, which passes the test, so the feature turns
  on with nothing to use. Reported, in every non-test file: `is None`, `is not None`, `== None` and
  `!= None` on `os.environ.get("X")` or `os.getenv("X")` (also `key="X"`, through
  `from os import ...` and aliases, through a walrus, and on a name assigned once from one, such as
  a module constant `API_URL = os.getenv("API_URL")`; a parameter, `except` name, function, class
  or import of the same name is another name); `"X" in os.environ` and `not in`; and a string
  default (`os.getenv("PORT", "8000")`, `os.environ.get("HOST", default="localhost")`, or a name
  holding one), which an empty value skips. A default of `""` or `None` gives the same result and
  passes, and a default that is not a string is left to ruff `PLW1508`. Not reported either: a
  `None` test joined by `and`/`or` with a test of the value itself (`url is not None and
url.strip() != ""`, `len(...)`, `bool(...)`, the value, or any method call on it), and a line
  where `process-env-access` (outside the composition root) or `hardcoded-secret` already
  reports, whose fix removes the read or the default. The allowed form tests the value for truth:
  `if not os.environ.get("API_URL"):`, `os.environ.get("PORT") or "8000"`, `.strip()` first when
  blanks count as empty. When an empty value is a real setting, add an exception for the rule. The TypeScript preset reports the same mistake as
  `nitpicker/no-undefined-only-env-check`, and the Java and Kotlin presets on Spring configuration
  as `pmd/SpringNullOnlyConfigCheck`.
- `process-stream-access` reports `sys.stdout`, `sys.stderr`, `sys.__stdout__` and `sys.__stderr__`,
  also through `from sys import stdout`, import aliases, `getattr(sys, "stdout")` and
  `sys.modules["sys"]`, and `from sys import *` itself, once per site in every non-test file that is not a composition root, as
  defined for `process-env-access` above. Code under an `if __name__ == "__main__":` guard is exempt
  too, in any file. Every reference counts, including read-only facts such as
  `sys.stdout.isatty()` or `sys.stdout.encoding`: take them from the writer the entry point passes in.
  A name counts only when the file imports it from `sys`, so a parameter or class called `sys`
  in a file that does not import the module is not reported. `sys.stdin` is not reported. The allowed form is a `TextIO` parameter written with `out.write(...)`
  or `print(..., file=out)`, which ruff `T201` accepts; the entry point passes `sys.stdout` or
  `sys.stderr`. A function that only forwards the real stream is covered by a test that passes
  `io.StringIO()` or pytest's `capsys`; the passing line itself sits in the entry point or the
  `__main__` guard, which the coverage step leaves out.
- `service-locator-lookup` reports a service looked up in a dependency-injection container instead
  of received as a parameter: `injector` (`Injector.get`, `create_object`, `call_with_injection`), `punq`
  (`Container.resolve`, `resolve_all`), `lagom` (`container[Service]`, `resolve`), `kink`
  (`di[Service]`), `dependency_injector` (calling a provider of a `DeclarativeContainer` or
  `DynamicContainer` class defined in the project: `Container.mailer()`, or `container.mailer()` on an
  instance) and `that_depends` (`Container.mailer()`, `.resolve()`, `.resolve_sync()` on a provider of a
  `BaseContainer`). The receiver is resolved through imports, aliases, `from` imports, re-exports from a
  package `__init__`, module-level instances of other project modules, `self.x = Container()` and
  parameters or attributes annotated with the container class (also `"Injector"`, `Injector | None`,
  `Optional[...]`, `Union[...]`), `x = injector or Injector()`, a function annotated to return the
  container, an alias of an instance and the names a `from injector import *` brings in. A lookup
  method used as a value counts too (`map(injector.get, types)`, `functools.partial(c.resolve, M)`,
  `getattr(injector, "get")` with a literal name, `Injector.get(injector, M)`, `di.__getitem__`). A
  project module named like a library (`injector/__init__.py`, `punq.py`) is the project's own code,
  not the library. A name is resolved by scope: a parameter or a local of the
  function shadows a module-level container or helper of the same name. A project container or
  `injector.Module` that extends another one is followed through its bases. A method that is only
  named `get` or `resolve` on another object is not evidence, and assigning `container[Service] = ...`, `@inject`
  with `Provide[...]` and the container's `wire` and `config` calls are wiring, not lookups, and so is
  a lookup inside a registration factory (`di[Mailer] = lambda di: ...`, `container.register(Mailer,
factory=make_mailer)`, `injector.binder.bind(...)`). A call to a project function, method, class
  method, static method or constructor (also through a helper of a helper, a re-export, `import *`
  or an import alias) whose own body looks a service up counts as a lookup at its call sites; a
  closure the function only defines does not. The subject names the helper, the underlying call and
  the file of that call (`resolve_mailer via punq.Container.resolve in src/shop/shared.py`). Not in tests, in a composition
  root (see `process-env-access` for what counts as one, including `python.entryPoints`, and a
  module with a top-level `if __name__ == "__main__":` guard, a script), nor in a
  class that extends `injector.Module` or `injector.Provider`. A helper declared in a composition
  root is a lookup when it is called from outside the roots; the lookup inside the root stays allowed.
- `shell-command` reports running a command through a shell: `shell=True` or a `shell=` value that
  is not a literal (also from `**{"shell": True}`), a list starting with `sh`, `bash`, `cmd`,
  `powershell` and the other shells followed by `-c`, `/c` or a similar flag, and the `subprocess`,
  `os.exec*`, `os.spawn*`, `pty.spawn` and `asyncio.create_subprocess_*` calls (also
  `create_subprocess_shell`). A list of arguments, or a fixed command string that ruff already
  accepts, is the allowed form. Not in tests.
- `future-without-exception` reports a future that only a callback completes, and only with a
  result: a local assigned from `loop.create_future()` (any receiver, `asyncio.get_running_loop()`
  included), `asyncio.Future()` or `concurrent.futures.Future()` whose `set_result` is called inside
  a nested function or lambda, or passed as a callback (`register(reply.set_result)`,
  `loop.call_soon_threadsafe(reply.set_result, value)`), while nothing in the function calls or
  passes `set_exception` or `cancel` on it. When the work behind the callback fails, the future
  never completes and whoever awaits it waits forever. Allowed: a failure path that calls
  `set_exception` (`register(reply.set_result, reply.set_exception)`, or an `except` in the callback
  that sets the exception), `cancel`, or a coroutine API that raises by itself
  (`loop.run_in_executor`, `asyncio.to_thread`). A future stored in a container, an attribute or
  another name, or passed to a call other than `asyncio.wait_for`, `shield`, `wait`, `gather`,
  `wrap_future` or `as_completed`, is left to that owner and not reported. `set_result` called
  directly in the function body completes the future at once and is not reported. A future awaited through
  `asyncio.wait_for(reply, 5)` is still reported: the wait ends, but the failure turns into a
  `TimeoutError` that hides the real error. Not in tests or
  test support. The TypeScript and JavaScript presets report the same mistake on a `new Promise`
  executor (`nitpicker/require-promise-reject`); Python's node-style callbacks with an error first
  argument are rare, so that half of the TypeScript rule has no Python form. `loop.run_in_executor` needs no
  rule either: awaiting the future it returns raises the function's exception by itself.
- `subprocess-without-timeout` reports waiting for a child process without a deadline:
  `subprocess.run`, `call`, `check_call` and `check_output` without `timeout=` or with `timeout=None`
  (also through a `**options` dict and a `functools.partial`, reported where the partial is called),
  `subprocess.getoutput` and `getstatusoutput` (they take no timeout), `wait()` and `communicate()`
  without a timeout on a `subprocess.Popen` (a chain, a local, a `with` target or a `self.` attribute
  set in the class), and `wait()` or `communicate()` on an `asyncio.create_subprocess_exec`/`_shell` or
  `anyio.open_process` process and `anyio.run_process`/`trio.run_process` outside a deadline in the
  same function: `asyncio.timeout`, `asyncio.timeout_at`, `async_timeout.timeout`,
  `anyio.fail_after`/`move_on_after`, the trio equivalents, or a call wrapped (at any depth) in
  `asyncio.wait_for(..., timeout)` or `asyncio.wait(..., timeout=...)`, each with a value other than
  `None`. A wait held in a variable and passed to `wait_for` later, a Popen returned by a project
  helper, and a function passed to `run_in_executor` by reference are not followed. A call with
  `**kwargs` whose keys are unknown is not reported. Not in tests or test support, where the test run
  has its own limits. A program whose purpose is to run a child to completion, such as a build
  wrapper, takes an exception.
- `unbounded-wait` reports a wait for a worker without a timeout: `result()` and `exception()` without `timeout=`
  (or with `timeout=None`) on a `concurrent.futures.Future`, a future from `submit` on a `ThreadPoolExecutor` or
  `ProcessPoolExecutor`, or an `asyncio.run_coroutine_threadsafe(...)` result; `concurrent.futures.wait` and
  `as_completed` without `timeout`; and `join()` without a timeout on a `threading.Thread`, `Timer` or `multiprocessing.Process` (also a
  subclass). The receiver is followed through imports and aliases, locals, `with` targets, `self.` attributes set in the
  class, a loop over a list of submitted futures and a parameter annotated `concurrent.futures.Future` (also `Optional[...]`, `X | None` and string annotations). An
  `asyncio.Future`, a receiver of unknown type and a call with `**kwargs` or `*args` are not reported. Not in tests or
  test support. TypeScript and JavaScript have no counterpart, since a promise has no blocking wait. A program whose
  purpose is to wait for the work to finish, such as a shutdown that joins the worker it just stopped, takes an
  exception.
- `blocking-helper-in-async` reports a call from an `async def` to a plain function of the project that blocks the
  event loop: the helper (a module function, an imported one or a `self.` method, up to three calls deep) calls
  `requests` or `httpx` module-level `get`, `post`, `put`, `patch`, `delete`, `head`, `options` or `request`,
  `urllib.request.urlopen`, `time.sleep`, `os.system` or `subprocess.run`, `call`, `check_call` or `check_output`, or
  one of the sinks below. The sinks are: a Django ORM terminal on a manager or queryset of a model class of the
  project (`Model.objects.get`, `first`, `last`, `count`, `exists`, `create`, `update`, `delete`, `get_or_create`,
  `update_or_create`, `in_bulk`, `aggregate`, `earliest`, `latest`, `bulk_*`, a chain such as
  `Model.objects.filter(...).count()`, and iteration of a queryset in a `for`, a comprehension or `list(...)`);
  `ssl.create_default_context` with `cafile` or `capath`, and `load_verify_locations`, `load_cert_chain` or
  `load_default_certs` in a file that imports `ssl`; `Path` `read_text`, `read_bytes`, `write_text` and `write_bytes`
  in a file that imports `pathlib`, and `open` in a helper; `acquire` or `with` on a `threading` lock, semaphore or
  condition assigned in the same file or on a `filelock` lock; and `get_connection` in a file that imports `airflow`,
  and every name in `python.blockingGetters` (a method name such as `fetch_secret` or a dotted name such as
  `hook.read_token`; it adds to the built-in Airflow getter). A call that the async function makes itself is left to
  ruff `ASYNC210`, `ASYNC220`, `ASYNC221`, `ASYNC222`, `ASYNC230`, `ASYNC240` and `ASYNC251` when ruff covers it
  (HTTP, subprocess, sleep, `open`, `os.path`); the sinks ruff does not cover are reported there too, with the subject
  `Order.objects.first`, `ssl.create_default_context` or `LOCK.acquire`, and `asyncio.get_event_loop()` inside a
  coroutine is reported with that name, since `asyncio.get_running_loop()` is the form that returns the running loop.
  The async ORM forms (`aget`, `acount`, `acreate`, `async for`), a callable passed to `sync_to_async`,
  `database_sync_to_async`, `asyncio.to_thread` or `run_in_executor` (it is not called in the async function, so it is
  not a sink), an awaited call, an async comprehension, a non-blocking or timed lock `acquire`, `read_text` and its
  kind on an `anyio`, `trio`, `aiopath` or `aiofiles` path, and an `ssl.create_default_context()` without a file
  argument are not reported. A helper passed to `asyncio.to_thread`, `run_in_executor` or a lambda is not called there
  and is not reported; neither is an async helper, a decorated helper, a method of another object, a session or client
  instance and CPU work. Not in tests or test support. Work done at startup, before the loop serves requests, takes an
  exception. The helper is found by its last definition in the module, as a `self.` or `cls.` method (also of a
  same-module base class) or as `ClassName.method`; a name that the async function or helper rebinds (a parameter, a
  local assignment, a nested `def`) is not followed, and a rebound `requests` or `time` is not the library. A
  generator helper that is only called, `time.sleep(0)`, `__init__` through `A()`, properties, `from helper import *`
  and a helper whose module is outside the project are not followed. Two calls to the same helper on one line are one
  finding. The TypeScript, Java and Kotlin presets have no counterpart for helpers: detekt `SleepInsteadOfDelay`
  covers a direct `Thread.sleep` in a suspend function. Sync code that runs the async twin of a method and waits for
  it (`asyncio.run(fetch_async(x))` or `executor.submit(...).result()` when `fetch(x)` exists) has no rule: the
  project's own sync wrapper over the async implementation (`def fetch(x): return asyncio.run(fetch_async(x))`) is the
  legitimate form of the same call, and a rule cannot tell the two apart by reading the twin's name and parameters.
- `time-unit-mismatch` reports time values in two different units that meet without a conversion. Units
  come from the API (`time.time()`, `time.monotonic()`, `time.perf_counter()`, `datetime.timestamp()` and
  `timedelta.total_seconds()` in seconds, the `_ns` variants in nanoseconds, the JWT claims `exp`, `iat`,
  `nbf` and `auth_time` read by subscript or `.get`) and from name suffixes (`_ms`, `_millis`, `_seconds`,
  `_secs`, `_nanos`, `_micros`, `_minutes` and their camel-case and upper-case forms; a ratio such as
  `MS_PER_SECOND` has no unit). A name assigned once takes the unit of its value, and `* 1000`, `/ 1000`,
  `// 1000` (also through a unit-less constant), `int()`, `round()` and `math.floor` convert or keep it.
  Reported: a `+`, `-` or comparison of two units; a name, attribute, dictionary key, default or keyword
  argument in one unit that gets a value in another; an argument of one unit where the call takes another
  (`time.sleep`, `asyncio.sleep`, `datetime.fromtimestamp`, the positional and keyword arguments of
  `timedelta`, a module-level function whose parameter is named with a unit); and an epoch time passed to
  `numpy.int32`, `numpy.uint32`, `ctypes.c_int` or `ctypes.c_int32`. Not in tests or test support. The same
  rule runs as `nitpicker/time-unit-mismatch` (TypeScript, JavaScript), `pmd/MixedTimeUnits` and
  `pmd/EpochNarrowedToInt` (Java) and `kotlin-source/TimeUnitMismatch` (Kotlin).
- `sql-string-formatting` reports SQL text built at run time that reaches a query call. A value is
  built when an f-string, `%`, `+`, `+=`, `.format`, `.format_map`, `string.Template(...).substitute` or
  `.join` puts a piece into it that is not provably inert, followed through local names, parameter
  defaults, module constants, class attributes and `self.x` set in the class (or a dataclass field),
  attributes of a project module (`settings.TABLE`), constants and helper functions imported from other
  project modules (with the call's arguments bound to the helper's parameters), comprehensions and lists
  filled by `append`/`extend`. Inert pieces are literals, numbers (`int(x)`, `len(ids)`), placeholder
  lists built from placeholders alone (`", ".join(["%s"] * len(ids))`, `"?" * n`, `("%s" for _ in ids)`,
  rows such as `"(%s, %s)"`), optional filters whose every `append` is constant text
  (`conditions.append("name = %s")` joined with `" AND "`), a subscript or `.get` of a dict, tuple or list of
  constant names (`COLUMNS[key]`), a loop over such a tuple or over the keys or values of a constant dict
  (also `MappingProxyType`, `frozenset` and `sorted` of one), the counter of `enumerate` (`f"${n}"`), a name
  checked against a constant collection before use (`if column not in ALLOWED: raise ...`, also `return`,
  `continue` or `break`, an enclosing `if column in ALLOWED:` and a comprehension filter), a parameter or a
  pydantic or dataclass field annotated `Literal[...]`, `int` or an `Enum`/`StrEnum` class of the project
  (and `.value`; a union counts only when every member does), a Django `_meta.db_table`, `get_field(...)`
  and `concrete_fields` columns, SQLAlchemy metadata (`__tablename__`, `Table("name", ...)` and its `.name`,
  `.c`, `.columns`, `metadata.tables`, `sorted_tables`, `inspect(Model).columns`), quoting calls
  (`quote_name`, `quote_ident`, `escape_identifier`, `dialect.identifier_preparer.quote`), psycopg
  `sql.Identifier`, `sql.Literal` and `sql.Placeholder`, and rows from `cursor.mogrify`; anything else,
  including a parameter or an unknown call, is not. The query calls are matched by name, as in the
  TypeScript rule: any name containing `query`, `sql` or `execute` (`execute`, `executemany`, `run_sql`,
  `read_sql`, `exec_driver_sql`, but not `execute_command` or `to_sql`), a name starting with `fetch`,
  `prepare`, `mogrify`, `raw`, `text`, `exec` and the `copy_*` calls, also through an alias
  (`run = cursor.execute`), `getattr(cursor, "execute")` and `functools.partial`, plus psycopg2
  `execute_values`/`execute_batch`. The static text must look like SQL: a statement (`SELECT`, `INSERT`,
  `UPDATE`, `DELETE`, `WITH`, `MERGE`, and DDL: `CREATE`, `ALTER`, `DROP`, `TRUNCATE`), or a clause in SQL
  shape (`WHERE name =`, `ORDER BY`, `LIMIT`, `SET x =`); a lone upper-case `AND`, `OR`, `IN` or `ON`, as in
  a search query, is not SQL. The raw builders of query libraries
  report any built piece, since their argument is SQL by definition: SQLAlchemy `text` and `literal_column`
  (also inside `.where(...)`, `.order_by(...)`), peewee `SQL` and psycopg `sql.SQL` (and `sql.SQL(value)` as
  an argument of `sql.SQL(...).format`, while `.format` on a `sql.SQL` with `sql.Identifier`/`sql.Literal`
  is the safe composition). A project function or method that passes one of its parameters (positional or
  keyword-only) straight to a query call is a wrapper, and its call sites are checked too (two levels). The
  advice names the placeholder style of the project's driver, read from its dependencies: `$1` for asyncpg,
  `?` for aiosqlite, `:name` for `databases`, `%s` otherwise. Django `.extra` and `RawSQL` are left to
  ruff `S610` and `S611`, which report them already. Prose, log and exception text with SQL words never
  reaches a query call and passes. It replaces ruff's `S608`, which flags every string that looks like SQL.
- `tls-verification-off` reports what ruff `S501` and `S323` miss: `verify=` on `requests`, `httpx`,
  `boto3`, `aiohttp` and session or client calls when the value can be `False` (a condition such as
  `verify=not DEBUG`, a comparison with the environment such as `os.environ.get("X") != "0"`, `bool(...)`,
  `strtobool`, `env.bool`, a conditional expression with a `False` branch, an `or` whose last operand can be
  `False` or an `and` whose operands can, or a name, parameter default, class attribute or imported
  constant bound to one of those; `ca or True` and `env or certifi.where()` cannot be `False` and pass),
  also through an options dict (a literal, `dict(...)`, one built in steps, `**options`) and
  `functools.partial`, and a literal `False` on calls `S501` does not cover (a session, `boto3`);
  `session.verify = False` and the same conditions; `ssl._create_default_https_context =
ssl._create_unverified_context`; `check_hostname = False` and `verify_mode = ssl.CERT_NONE` on a client
  context (also `ssl.VerifyMode.CERT_NONE` and `0`, and through `setattr`); urllib3 `cert_reqs="CERT_NONE"`
  and `assert_hostname=False`; `cert_reqs`/`ssl_cert_reqs` set to `CERT_NONE` (and redis
  `ssl_cert_reqs=None`) in calls and option dicts (websocket `sslopt`); aiohttp `ssl=False` (also a name
  bound to it) and `verify_ssl=False`; Elasticsearch and OpenSearch `verify_certs=False` and
  `ssl_assert_hostname=False`, kafka `ssl_check_hostname=False`, ldap3 `Tls(validate=CERT_NONE)`, docker
  `TLSConfig(verify=False)` and minio `cert_check=False`; Playwright `ignore_https_errors=True`, Selenium
  `acceptInsecureCerts` (a capability or `accept_insecure_certs = True`) and the browser flag
  `--ignore-certificate-errors` where it can reach a program (an argument list, a call, an attribute, also through a name, a property or a function that returns it; a flag that is only compared, printed, logged, raised, declared as an option
  of this program or returned as the name of a problem passes); MongoDB `tlsAllowInvalidCertificates`, `tlsAllowInvalidHostnames`,
  `tlsInsecure` set to a value that can be `True`, also in a connection URI, including one built with an
  f-string or `+`; and environment switches set in code or for child processes (`PYTHONHTTPSVERIFY=0`, an
  empty `CURL_CA_BUNDLE` or `REQUESTS_CA_BUNDLE`, `NODE_TLS_REJECT_UNAUTHORIZED=0`, `GIT_SSL_NO_VERIFY`). A
  switch behind an explicit command-line flag (`verify=not args.insecure`) is reported too; a project that
  wants such a flag lifts the rule for its path with `python.exceptions`. A server context
  (`ssl.Purpose.CLIENT_AUTH`, `PROTOCOL_TLS_SERVER`, `server_side=True`, also held on `self.context`, and
  uvicorn and similar servers) and a server option dict (one that sets `certfile`,
  `keyfile`, `ssl_certfile` or `ssl_keyfile`) pass: a server that asks for optional client certificates
  sets `CERT_OPTIONAL`, which is never reported. A literal `verify=False` on a
  module-level `requests` or `httpx` call is left to `S501`, so one site gives one finding. A `verify=`
  read from an attribute (`settings.CA_BUNDLE`) is not reported, since it can be a path. Text that mentions
  the settings (a warning, help text) is not read.
- `weak-hmac` reports HMAC with MD5 (or MD4, MD2): `hmac.new`, `hmac.HMAC` and `hmac.digest` with
  `hashlib.md5`, `"md5"`, a lambda returning one, `hashlib.new("md5")`, an import alias, a parameter default,
  a class attribute or a constant bound to one, also from another module and through `functools.partial`,
  pycryptodome `HMAC.new(..., digestmod=MD5)` and cryptography `hmac.HMAC(key, hashes.MD5())`. HMAC-SHA1 passes: its
  security does not rest on collision resistance, and TOTP, HOTP and OAuth 1.0a fix it. Ruff's `S324`
  does not look into `hmac`, and `hashlib.md5(..., usedforsecurity=False)` passes `S324` already; ruff's
  `S303` reports `hashes.SHA1()` and `hashes.MD5()` inside a cryptography `HMAC(...)`, so those findings are
  dropped after ruff runs, leaving HMAC-SHA1 allowed and HMAC-MD5 reported once, with the HMAC message. The
  rules script finds those sites from the syntax tree (an aliased `HMAC`, a hash held in a variable) and
  lists them in `rules-allowances.json`; it also lists SHA-1 in RSA-OAEP and `MGF1`
  (`padding.OAEP(mgf=padding.MGF1(algorithm=hashes.SHA1()), algorithm=hashes.SHA1(), ...)`), which rests on
  no collision resistance either. `hashes.Hash(hashes.SHA1())` stays an `S303` finding. An `S324` finding is dropped
  too, which narrows ruff's rule, when the digest is in a function named for a cache key, shard, partition, bucket,
  dedup or stable id, or is inside the parentheses of a `UUID(...)` call, and nothing in the function or the names
  around it speaks of a secret.
- `http-without-timeout` reports what ruff `S113` (module-level `requests` and `httpx` calls) misses:
  `urllib.request.urlopen` and an opener's `open` without a timeout, `http.client.HTTPConnection` and
  `HTTPSConnection` without one, a call on a plain `requests.Session()` (a local, a `with` target, a chain, a
  class attribute, a `self.` attribute set or annotated in the class, a dataclass field, or a module
  attribute of a project module) without `timeout=`, `timeout=None` (also through a constant such as
  `TIMEOUT = None`) on such a session or an httpx client, `getattr(session, method)(...)`,
  `functools.partial(requests.get, ...)` without a timeout, a urllib3 `PoolManager` or `urllib3.request`
  without one (urllib3 has no default), and an `aiohttp.ClientTimeout` that bounds nothing (no `total`,
  `connect`, `sock_read` or `sock_connect`, or each of them `None`, as in `ClientTimeout(total=None)`). `httpx` without a timeout passes: it has a 5 second default, and
  `S113` reports only an explicit `None`. `aiohttp.ClientSession` passes: its default `ClientTimeout` ends a
  request after 5 minutes. A project factory or `Session` subclass passes only when it sets a timeout: it
  mounts a timeout adapter on that same session in the same scope (a plain `HTTPAdapter` sets none),
  overrides `request` or `send` to set one, or binds `request` with `functools.partial(..., timeout=...)`.
  A call with `**kwargs` whose keys are unknown is not reported; `urlopen` is not reported when production
  code calls `socket.setdefaulttimeout` with a number.
- `client-without-timeout` reports a PostgreSQL connection made without a statement timeout, whose
  default wait has no limit: `psycopg.connect` (also `Connection.connect` and `AsyncConnection.connect`),
  `psycopg2.connect`, the `psycopg2.pool` pools and `psycopg_pool` pools (their `kwargs`) without an
  `options` string that sets `statement_timeout`; `asyncpg.connect` and `create_pool` without
  `command_timeout` (or `command_timeout=None`) or `server_settings={"statement_timeout": ...}`;
  `create_engine` and `create_async_engine` (also SQLModel's) on a `postgresql` URL (a string or
  `URL.create("postgresql+...")`) whose `connect_args` set none of them; and a Django `DATABASES` entry with
  a PostgreSQL or PostGIS `ENGINE` whose `OPTIONS` set no `options` string with `statement_timeout`. A DSN
  or URL text that carries a non-zero `statement_timeout`, `query_timeout` or `command_timeout` counts; a
  zero value or `None` sets no limit, and a DSN read from the environment does not count, since the code
  cannot show that it carries a timeout. Not reported: a call with `**kwargs` whose keys are unknown, an
  engine whose URL is not known to be PostgreSQL, a connection with a setup hook (asyncpg `setup` or
  `init`, a `psycopg_pool` `configure`, a SQLAlchemy `event.listen` or `listens_for` in the same file), and
  a `DATABASES` that the module changes after the literal. When the timeout comes from `PGOPTIONS` or the
  database role (`ALTER ROLE ... SET statement_timeout`), add an exception. boto3 clients are left out:
  botocore bounds each attempt with a 60 second connect and read timeout.
- `timeout-abandons-operation` reports a timeout that returns control while the work it bounded keeps
  running. Two asyncio forms are modeled, in any function, through `import` aliases and `from asyncio
import`: `done, pending = await asyncio.wait(tasks, timeout=...)` (or a `return_when` other than
  `ALL_COMPLETED`) when `pending` is dropped (`_`, `*_`, a bare `await asyncio.wait(...)`) or only
  read (`len(pending)`, `if pending:`, a log call, a loop that only logs, `pending.clear()`,
  `pending.copy()`), and `asyncio.wait_for(asyncio.shield(x), seconds)` when `x` is a task created in
  the same function (`asyncio.create_task(...)`, `ensure_future(...)`, also in an annotated
  assignment) or a direct call, and nothing later awaits it, cancels it or hands it on. The pending
  set counts as owned when a loop or comprehension over it calls `cancel()` or `add_done_callback()`
  on each task or awaits it, when it is passed to a call that is not a log or sizing call
  (`asyncio.gather(*pending)`, `owner.background.update(pending)`, a second `asyncio.wait(pending)`),
  returned, stored on an attribute, or used by a nested function. The same reads of the awaited
  collection count too: when the first argument of `asyncio.wait` is a plain name and the function
  cancels its tasks (`for task in tasks: task.cancel()`, also in a `finally`) or hands it on, the
  pending set is owned through it. A starred target (`done, *rest = ...`) is followed under its name
  like `pending`; any other unpacking, or keeping the whole result in one name, is not followed and is
  not reported. A shield over a parameter or an attribute is not reported, since its caller or object
  owns that task, and neither is a `wait_for` whose timeout is `None`. `asyncio.wait_for` and
  `asyncio.timeout` cancel the work on timeout, a `TaskGroup` owns its tasks, and Trio and AnyIO
  cancel scopes (`move_on_after`, `fail_after`) cancel, so none of them is reported. `asyncio.wait`
  without a timeout, or with `ALL_COMPLETED` and no timeout, has no pending set. Names must come from
  an import; a local called `asyncio` is not the module. The subject, and so the identity, is the
  construct with the keywords that make it return early (`asyncio.wait(timeout=...)`,
  `asyncio.wait(return_when=FIRST_COMPLETED)`, `asyncio.wait_for(asyncio.shield(task))`), not the
  line, and the message says what made it return.
- `unsafe-deserialization` reports what ruff `S301`, `S302` and `S506` miss: `yaml.unsafe_load`,
  `yaml.full_load` and their `_all` forms, `yaml.load_all` without a safe loader (`SafeLoader`, `CSafeLoader`,
  `BaseLoader` or a project class deriving from one at any depth; `S506` covers `yaml.load` only, and its
  finding is dropped when the loader is such a class), ruamel `YAML(typ="unsafe")` (also `y.typ = "unsafe"`
  set afterwards), `torch.load` with a `weights_only` that is not bound to `True` (a literal or a constant)
  or with an imported `pickle_module`, and without either only when the project uses torch below 2.6, where the
  default still unpickles (`weights_only=None` counts as leaving it out, and options that cannot be read say
  nothing; the installed version decides, then the lock file, then the declared range, where a pin in
  `requirements.txt` counts as a lock; when they
  leave it open the call is not reported), `numpy.load(..., allow_pickle=True)`,
  the pickle-based `joblib.load`, `cloudpickle.load` and `cloudpickle.loads`, keras and `tf.keras`
  `load_model(..., safe_mode=False)` and lxml `XMLParser(resolve_entities=True)` or `no_network=False`,
  also through an options dict or `functools.partial`. `jsonpickle.decode`,
  `dill`, `shelve` and `pandas.read_pickle` are `S301` findings already. A pickle round trip used to copy a
  value is an `S301` finding whose advice names `copy.deepcopy(value)`.
- `clock-now`, `random-in-domain`, `io-in-domain`, `logger-in-domain`, `module-state-in-domain` and
  `any-in-domain` apply to a directory named `domain` anywhere in the path (not tests). `io-in-domain`
  reports `open`, `input`, `time.sleep`, `os.system`, `os.popen`, file methods of a `pathlib.Path`
  (also one derived with `.parent`, `/`, `with_name`, `joinpath` or `resolve`), imports of
  `subprocess`, `socket`, `requests`, `httpx`, `urllib.request`, database and cloud clients and
  similar, and imports of an `adapters` package or module. `random-in-domain` also reports imports
  of the random-data and id generators `faker`, `mimesis`, `nanoid`, `shortuuid`, `cuid` and `cuid2`,
  `ulid.ULID()` with no argument and the `uuid6`/`uuid_utils` generators (`ULID.from_str(text)`
  and `uuid.UUID(text)` parse a value and are fine). `logger-in-domain` reports an import of
  `logging`, `structlog` or `loguru`, or of a project module whose last segment is `log`, `logger` or
  `logging` (also by a relative import such as `from . import logger`) or that sits in a `logger` or
  `logging` package; an import under `if TYPE_CHECKING:` is fine, as it is for the id, random and
  input-output imports above. Return a result that says what happened, or raise a domain error, and
  log it in `adapters/`; in `domain/` the `catch-log-without-exception` advice says the same instead
  of naming `logger.exception`. `module-state-in-domain` reports, once per state, a domain module that
  imports or reads another module's state: a module-level collection that some production function
  changes (what `module-level-mutable-state` reports at its definition) or a module-level instance of
  a project class that some production code changes, through an attribute assignment on it or a
  method of its class that assigns to `self` (`STORE = Store()` with `def add(self, item):
self.items.append(item)`), also through a package `__init__` that re-exports it and through
  `module.NAME` where `module` is an imported module; a parameter, local or attribute that only
  shares the name (`def apply(registry): registry.handlers`) is not followed. Constants that
  nothing changes (`LIMITS = {"default": 10}`), instances that nothing changes, and frozen values are
  fine: a frozen dataclass, `@attrs.frozen`, `@attr.frozen`, `@attr.s(frozen=True)`, a pydantic
  model with `model_config = ConfigDict(frozen=True)` (or `{"frozen": True}`) or a v1 `class Config:`
  with `frozen = True` or `allow_mutation = False`, a `NamedTuple` and an `Enum`. These are the TypeScript `domain-does-not-import-*` concerns: adapters,
  Node I/O and clients are `io-in-domain`, id libraries are `random-in-domain`.
- The domain rules also follow calls into project helpers outside `domain/` and `adapters/`: a
  domain call to a function, method or class (its `__init__`) of another production module that
  reads the clock, draws randomness or does input or output, itself or through further helpers, is
  reported at that call with the same rule id as the direct effect, and the message shows the path,
  for example `quote -> shop.shared.prices.fetch -> shop.shared.http.get_json -> requests.get`; a
  path longer than seven steps shows its first four and last two around `...`. The finding's
  subject and identity are the helper's qualified name (`shop.shared.prices.fetch`), not the path,
  so a change inside the helper keeps it and two helpers both named `fetch` stay apart. Calls are
  resolved through `import x as y`, `from x import f as g`, relative imports, names re-exported by
  a package `__init__`, `Class.method`, `self.method`/`cls.method` inside the same class, and bare
  decorators (`@register` is a call of `register`); recursion between helpers is followed once. A
  name means what the module binds at the top level: a function's own parameters and locals, and an
  import inside another function, do not change it, a later top-level assignment (`run = lambda:
1`) replaces an import, a definition inside a top-level `if` or `else` is preferred over an import
  in the other branch, and both sides of a `try`/`except ImportError` fallback count. An absolute
  import resolves to a project module only by its exact name, or by a shorter suffix whose first
  segment is a project directory that is neither a standard-library module nor installed outside
  the project, so `import json`, `import email` or `import redis` never resolve to a project's own
  `json.py`, `email.py` or `redis.py`. A helper that takes the clock,
  random source or client as a parameter (`def stamp(clock): return clock()`) stays legal, as do
  importing a helper without calling it, type-only imports and helpers nobody calls. Not followed,
  so not reported: methods of module-level or injected objects (`client.fetch()`), inherited
  methods, nested functions and lambdas, `getattr` and other dynamic calls, decorators that wrap
  a helper, and third-party code beyond the effect lists. Helper effects come from the same lists
  as the direct rules plus the HTTP (`requests.get`, `httpx.post`, `urlopen`), subprocess, socket,
  `shutil`, `tempfile`, `glob` and client-factory calls (`sqlite3.connect`, `create_engine`,
  `requests.Session`, `boto3.client`), and methods called on a client created in the same
  function. When a helper reaches an effect both through another domain module and directly, the
  path shown is the one that stays outside `domain/`. A helper that only logs is not reported; the TypeScript rule
  `domain-does-not-reach-io-through-shared` also counts reaching a logger package. Calls into
  another domain module or into `adapters/` are left to that module's own findings and to the
  import finding, so one cause gives one finding.
- `import-time-effect` reports an external effect that runs while a production module is imported:
  top-level statements (also inside top-level `if`, `try`, `for` and `with` blocks and the `else` of
  a main guard), class bodies, default argument values and decorators. Effects are the input and
  output calls above (`open`, `Path(...).read_text()`, HTTP requests, subprocesses, sockets,
  `sqlite3.connect`, `psycopg.connect`, `pymongo.MongoClient`, `os.makedirs`, `time.sleep`), starting
  a thread, process or scheduler (`threading.Thread(...).start()`, a name bound to one and then
  started, `ThreadPoolExecutor().submit`, an apscheduler scheduler's `start`, `multiprocessing.Pool`),
  `asyncio.run`, `uvicorn.run`, a `logging.FileHandler` without `delay=True`, `smtplib.SMTP(host)`,
  registrations that change the process (`atexit.register`, `signal.signal`,
  `threading.Timer(...).start()`, a `sched.scheduler`'s `run`, `logging.basicConfig(filename=...)`),
  package data and data files read like a path (`importlib.resources.files(...).read_text()`,
  `importlib.resources.read_text`, `pkgutil.get_data`, `pandas.read_*`, `numpy.load`,
  `nltk.download`), `Base.metadata.create_all`, and a method that does I/O on a client bound at
  module level (`ENGINE.connect()`, `S3.download_file(...)` on `boto3.client`, `CACHE.ping()` on
  `redis.Redis`; `pipeline()` and other local methods are fine), also when the name is bound in a
  class body or with an annotation, directly or through a project helper, function or class
  constructor (the message shows the path, as above), a helper reading a module-level `Path`
  constant included. The finding names the receiver as written (`ENGINE.connect`,
  `threading.Thread(...).start`). A bare decorator (`@register`) counts as a call of that
  function. Allowed: anything under a main guard (`if __name__ == "__main__":`, also written
  `"__main__" == __name__` or joined with `and` to another condition) or `if TYPE_CHECKING:`, function and class definitions, lazy
  factories (a function defined but not called at import), lambdas, pure constants,
  `logging.getLogger`, dataclasses and enums, `TypeVar`, `re.compile`, `Path(__file__).resolve()`
  and other path arithmetic, and creating a lazy client that connects only on first use
  (`requests.Session()`, `httpx.Client()`, `create_engine(url)`, `redis.Redis()`, `boto3.client`,
  `smtplib.SMTP()` without a host). Composition roots are exempt, as defined for
  `process-env-access` above (the Django settings module and `manage.py`, `wsgi.py` and `asgi.py`
  included), so is a file listed in `python.entryPoints`. Test files and test support, as defined
  for the security rules above, are out of scope. Reading the environment at import is
  `process-env-access` and is not reported again; in a `domain` module, input and output at import
  is reported once, as `io-in-domain`. Differences from the TypeScript `report-module-load-effects`:
  - Exempt files: TypeScript exempts the detected app entry and `layout.entryPoints`; Python also
    exempts every composition root by name, folder or factory (`main.py`, `cli.py`, `worker.py`,
    configuration modules, a module defining `create_app`, `pyproject.toml` script entry points).
  - Test scope: TypeScript skips test files and test directories; Python skips test files and the
    test support (`testing/`, `fixtures/`, `mocks/` and the other support folders that production
    code does not import).
  - Reported only in TypeScript: reading the clock or a random value at import (`Date.now()`,
    `Math.random()`, `crypto.randomUUID()`; in `domain/` Python reports these as `clock-now` or
    `random-in-domain`), any `process.*` call, a side-effect-only import, top-level `await`, a
    static block, and a top-level expression statement or control flow on its own. Python reports
    only the effects such statements run.
  - Reported only in Python: effects in expression statements, class bodies, default values and
    decorators (TypeScript reports effect calls only inside a module-level declaration), and effects
    reached through a project helper.
- `module-level-mutable-state` reports a module-level `dict`, `list`, `set` or `collections`
  container that a function changes (item assignment, `del`, `append`, `update`, ...), once, at its
  definition; a collection that is only read, a local of the same name and a module-level change
  are fine. `PLW0603` covers rebinding with `global`.
- `atomic-update-across-await` reports a lost update in an `async def`: an assignment or augmented
  assignment to shared state whose value reads that same state before an `await` in the same
  statement (`self.total += await fetch()`, `self.total = self.total + await fetch()`,
  `self.total = await fetch(self.total)`, `cache[key] = cache[key] + await load()`,
  `self.counts[key] = self.counts.get(key, 0) + await load()`), or that uses a local holding a read
  of the state made before an `await` (`current = self.total`, `delta = await fetch()`,
  `self.total = current + delta`). Shared state is an attribute chain or subscript rooted at the
  method's `self` or `cls` (also from a nested function), at a module-level name (a dict, an
  object, a class), or a bare name declared `global` or `nonlocal`.
- A saved read is followed through the locals that carry it: a local computed from it
  (`next_total = current + 1`), changed in place (`current += 1`, `current += await fetch()`), an
  annotated local (`current: int = self.total`), an element of a tuple assignment and a walrus
  (`(current := self.total)`). It is followed into the `except`, `else` and `finally` blocks of a
  `try` whose body holds the `await`, into both arms of an `if`, and around a loop, so a read saved
  in one iteration and written in the next is reported. A local reassigned to a value that does not
  read the state, and the result of an awaited call that was given the state
  (`replaced = await fetch(self.total)`, then `self.total = replaced`) are not followed.
- Awaiting into a local first, a local, a parameter object, in-place mutation
  (`self.items.append(await fetch())`), a read after the `await`
  (`self.total = await fetch() + self.total`), a check then set
  (`if key not in self.items: self.items[key] = await fetch()`) and a saved value restored after
  the location was deliberately set (save `self.state`, set it, `await`, put the saved value back)
  pass.
- An update inside `async with` on a lock that admits one task at a time and that every task
  shares passes. A lock is trusted only when every assignment to it in the file builds one at
  module level, at class level or in `__init__` (import aliases followed): `asyncio.Lock` or
  `Condition`, `anyio.Lock` or `Condition`, `trio.Lock`, `StrictFIFOLock` or `Condition`, a
  semaphore or capacity limiter built with one slot (`asyncio.Semaphore()`, `asyncio.Semaphore(1)`,
  `BoundedSemaphore(value=1)`, `anyio.Semaphore(1)`, `anyio.CapacityLimiter(1)`, the `trio`
  equivalents), a dataclass `field(default_factory=asyncio.Lock)`, or, in `__init__`, a local or
  module name that holds such a lock. `self.gate` and `cls.gate` are looked up in their own class
  (a class-level lock included) and then in its base classes of the same file, so two classes may
  use one attribute name for different locks; `self.locks[key]` is trusted when `self.locks` is a
  `defaultdict` of such locks. Anything else is reported: a lock or semaphore built in the method
  that takes it (no other call shares it), an attribute assigned again outside `__init__`, a
  semaphore or limiter with more than one slot or a size that is not the literal `1` (also after
  `limiter.total_tokens = 5`), a conditional, factory or `or` construction, a lock passed in as a
  parameter or injected through `__init__`, and an annotated dataclass field without a factory. A
  name that the file never assigns and that is not a parameter (a lock set up in another module)
  is trusted when it contains `lock` or `mutex`; that is the only guess. `await cond.wait()` and
  `await cond.wait_for(...)` on the condition that is held release it, so a read made before the
  wait is stale after it. A read saved before the lock was taken is still stale.
- Source and test files are checked. Not covered: a local alias of shared state
  (`state = self.state`, then an update of `state.total`), `yield`, an `await` hidden in a helper
  the statement calls, and a lock taken by hand (`await lock.acquire()`); lift a serialized path
  with a `python.exceptions` entry. On a module dict the line also gets
  `module-level-mutable-state`, which asks where the state lives; the two findings are different
  failures and both apply. No ruff rule covers this hazard (checked against ruff 0.16.9). Run over
  the standard library and installed async packages it reported nothing, which measures false
  positives only.
- Parity with the other presets ([the matrix](../../spec/checks.md#updates-across-a-suspension)):
  `self` and `cls` are followed, a saved local is followed, a lock is recognized when proven shared
  and exclusive, and a semaphore or limiter only when proven to have one slot. The TypeScript rule
  does not follow `this` and recognizes no lock; the Kotlin rule recognizes `Mutex.withLock` and a
  one-permit `Semaphore`.
- `unsafe-path-join` follows the parameters of a function through `/`, `Path(...)`,
  `os.path.join`, `joinpath` and f-strings into file operations (`open`, `read_text`, `unlink`,
  `shutil.*`, `send_file`, ...). It stays quiet when the function checks containment
  (`is_relative_to`, `relative_to`, `startswith`, `commonpath`) in an `if`, or in a `try` whose
  handler exits; for values converted with `int`, `uuid.UUID`, `secure_filename` or `basename`,
  or reduced to `.name`; for parameters annotated `Literal`; and for the entries of
  `os.listdir`, `os.scandir` and `os.walk` (also inside `sorted(...)`) joined onto the directory
  that was listed, which is the same rule the TypeScript preset applies to `readdir` entries.
- `handwritten-boundary-guard` reports `isinstance` on a value that came from `json`, `yaml` or
  `tomllib` parsing, `.json()` or an `Any` parameter, and `TypeGuard` or `TypeIs` functions over
  `Any` or `object`. `pydantic-any-field` and `pydantic-extra-allow` look at classes deriving from
  `BaseModel`, `BaseSettings` or `RootModel` anywhere (v1 `Config` and `Extra.allow` too).
- `eager-relationship` reports a SQLAlchemy `relationship` (or `backref`) mapped with
  `lazy="joined"`, `"subquery"`, `"selectin"`, `"immediate"` or the legacy `lazy=False`, also
  Flask-SQLAlchemy's `db.relationship` and SQLModel's `Relationship(sa_relationship_kwargs=...)`.
  Every query of the model then loads the related rows. Leave `lazy` at its default (or
  `"raise"`) and load per query with `options(selectinload(...))` or `joinedload(...)`. Port of
  the JVM `JpaLazyFetching`.
- `many-to-many-cascade-delete` reports a `cascade` with `all`, `delete` or `delete-orphan` on a
  `relationship` with `secondary=` (and on its `backref`), and SQLModel's `cascade_delete=True` or
  `sa_relationship_kwargs={"cascade": ...}` on a `Relationship` with `link_model=`: deleting one
  owner deletes rows that other owners still share. `secondary` also counts when it is passed
  positionally or through `sa_relationship_kwargs`; `single_parent=True` and `viewonly=True` are
  not reported. Port of
  the JVM `JpaManyToManyCascade`. Both rules check production sources only. Django has no eager
  mapping option (`select_related` and `prefetch_related` are per query) and its `on_delete`
  cascades are on foreign keys, not on a `ManyToManyField`, so neither rule applies to it.
- `repeated-string-literal` counts a string of five characters or more (with a letter or digit) used
  three times or more in a file (not tests, not generated migrations) and reports each use from the
  third on. Not counted: annotations, f-string parts, keyword arguments (Kotlin exempts named
  arguments the same way; TypeScript and JavaScript exempt JSX attribute values, Java has none),
  dictionary keys, the value under a
  `type`/`kind`/`tag`/`variant` key, a comparison with an attribute or subscript of that name
  (`node.type == "order-placed"`), subscript keys, `match` patterns, docstrings and bare strings,
  `Literal[...]` subscripts, `__all__` and class-body lists, the first argument of a translation or
  message-key call, and idiomatic text (encodings, HTTP methods, argparse actions, MIME types, time
  formats). The minimum length, the number of allowed uses and those lists are defined once in
  [`shared/literals/repeated-literal-exemptions.mts`](../../shared/literals/repeated-literal-exemptions.mts);
  `literal-exemptions.test.mts` fails when `literals.py` drifts from it. The message ends with the
  `exceptions` route for the rule like every other Python rule.
- `generic-name` reports a file, a folder or a class (nested ones too) whose last name word is `util`,
  `utils`, `utility`, `utilities`, `helper`, `helpers`, `manager`, `managers`, `common`, `commons`,
  `misc` or `miscellaneous` (the list in `shared/naming/smell-words.mts`, which the Kotlin preset uses
  too; trailing digits and version words such as `v2` are ignored). A last word that only wraps the
  real one (`functions`, `funcs`, `methods`, `module`, `modules`, `mixin`, `mixins`, `base`, `classes`,
  the container words of the same module) is skipped, so `util_functions`, `helper_module`,
  `OrderHelperMixin` and `HelperBase` are reported and `LoggingMixin` or `ModelBase` are not; a word
  elsewhere in the name (`common_prefix`, `get_common_ancestor`) is not reported. Test
  files are skipped. A class that extends a type with the same ending (`class SessionManager(CacheManager)`),
  a `managers.py` that holds a framework manager (`models.Manager`), `context_manager` and the roles
  `Authentication`, `Transaction`, `Cache`, `Entity`, `Session`, `Connection`, `Lock` and `Resource`
  before `Manager` or `Managers` (`ACCEPTED_MANAGER_ROLES` in the same module) are not reported.
- `forwarding-method-alias` reports a method of a class whose only statement is `return self.target(...)`
  (a bare `self.target(...)` when both return `None`, `return await` in an `async def`) passing its
  own parameters unchanged and in order (keyword-only parameters by name, `*args` and `**kwargs`
  spread) to a method of the same class with the same parameter names, kinds, annotations, defaults
  and return annotation. Both methods must be fully annotated, plain (no decorator, so `property`,
  `staticmethod`, `classmethod`, `overload`, `functools.cache` and `typing.override` pass) and
  defined once; dunder methods, `of` and `from_` pass. A method whose name a base class in the
  project defines (an override) passes, and so does every method of a class with a base the project
  does not define, except `object`, `ABC`, `Generic`, enum, `NamedTuple` and `TypedDict` bases and
  builtin exceptions (their own method names, such as `add_note`, are inherited names); an exception
  base from another package, a class with keyword arguments other than `metaclass`, and a name that
  is defined again under `if`, `try` or `with` in the class body, a name the class assigns as an
  attribute (`self.total = ...`), and every method of a class with `__getattr__` or
  `__getattribute__` are skipped. Test files are not
  checked. Findings of this rule in generated files (the generated-file list of the size limits) are
  dropped after the run, so a generated base class still counts for the classes that extend it. The
  finding identity is the class and method name, not the target, so renaming the target keeps it
  baselined. The message says to call the target directly and delete the alias; when a public alias
  forwards to a `_private` method it says to rename the target to the alias name instead. A
  structural `Protocol` implemented without inheriting from it cannot be seen, and an alias in a
  base class that subclasses override is reported; add an exception (`python.exceptions` in
  `nitpicker.config.json`) for a public alias that must stay.
- `boolean-flag-parameter` reports a positional `bool` parameter (annotated `bool` or
  `Annotated[bool, ...]`, as a string too, or defaulted to `True` or `False`; `int | bool` is not one,
  and a nullable `bool | None` is a tri-state, not a flag) of a public function or method that is a condition: the test of an
  `if`, a conditional expression, a `while`, an `assert`, a comprehension filter, a `match`
  subject or guard, also under `not`, `and` and `or`, as `flag is True` or `flag == False`, and
  inside a nested lambda or closure. The flag is keyword-only (`def send(message, *, urgent=False)`),
  two functions, or an enum. A name the code rebinds (a loop variable, a lambda parameter, an
  assignment) is not the flag. Private names (a leading underscore, which covers `__init__` and
  the other dunder methods), methods of a private class, nested functions, tests, methods named
  `set_*` or `with_*`, `@classmethod` and `@staticmethod` factories named `from_*`, `of` or
  `builder`, functions with `@override`, `@abstractmethod`, `@overload`, a property `setter`,
  `getter` or `deleter`, or a pydantic `field_validator`, `validator` or `model_validator`, and a
  flag that is only passed on or stored are not reported. A module function named `set_up_db` or
  `from_config` is checked. A method that overrides a base class without `@override` is reported;
  mark it `@override` (`typing_extensions.override` before Python 3.12). The finding names the
  class: `Mailer.deliver(urgent)`. The [parameter rules table](../internals/shared/rules.md#parameter-rules-across-presets)
  compares the presets.
- Unused arguments (ruff `ARG001`-`ARG005`) skip names that start with `_`, `*args` and `**kwargs`,
  `@override` and `@abstractmethod` methods, `@overload`, dunder methods other than `__init__`,
  `__new__` and `__call__`, and bodies that are only `...`, `pass`, a docstring or
  `raise NotImplementedError`. A callback signature that fixes a parameter the body does not read
  takes the `_` prefix (`def handler(event, _context)`); a parameter the framework passes by
  keyword (a FastAPI path parameter, a pytest fixture requested for its effect) keeps its name and
  the path gets an exception. Test files are skipped, as for the other `ARG` use.
- `hardcoded-secret` reports a secret string assigned to a name ending in `password`, `passwd`, `pwd`,
  `passphrase`, `secret`, `token`, `credentials`, `api_key`, `private_key`, `access_key`, `secret_key`,
  `auth_key`, `signing_key`, `encryption_key`, `hmac_key` or `jwt_key` (a trailing `value`, `raw`,
  `str`, `string`, `text` or `plain` is ignored; tokenizer marker tokens such as `eos_token` and
  `pad_token` are not secrets). The value rules are shared with the other presets
  (`shared/naming/secret-words.mts`, mirrored in `rules/credentials/spec.py`): six characters or more
  with letters and digits, or three character classes; for a `password`, `passwd` or `passphrase`
  name also eight characters or more with a lowercase letter followed by an uppercase one
  (`CorrectHorseBatteryStaple`, not a single word such as `Elephantine` or an all-lowercase
  `hunterhunter`). Not secrets: placeholders (`changeme`, `<...>`, `${...}`, `$NAME`, `{{...}}`,
  `{name}`, `%s`, `%(name)s`, `:name`, `****1234`), environment variable names, header names, lowercase
  paths and message keys (`prod/db-creds-v2`, `errors.token.expired_v2`, `/etc/app/creds.json`),
  regular expressions (`^...$`), URLs, a value equal to the name and an identifier that contains a
  secret word (`extra_token_1`, `newPassword`); a credential-shaped value is left to
  `credential-shape`. Where: a variable (also through `:=` and tuple unpacking), attribute,
  parameter default, keyword argument, dictionary entry, `setattr(obj, "password", ...)`, a subscript
  (`os.environ["DB_PASSWORD"] = ...`, `config["api_key"] = ...`), a `field(default=...)`, a
  `SecretStr(...)` or `SecretBytes(...)`, the `return` of a secret-named function or property without
  parameters, a literal built from parts, `bytes`, `.encode()` or `str()`, the literal that opens the
  value (`"...".strip()`, `"..." + suffix`, not `"...".format(...)`, `.join`, `.split` and other calls
  that make another value), or a fallback: `x or "..."`, either branch of a conditional, and the
  default of a settings read with a secret key or assigned to a secret name: `os.getenv`,
  `os.environ.get`/`setdefault`/`pop`, `get`/`getenv`/`setdefault`/`pop`/`str` on a receiver named
  `env`, `environ`, `environment`, `secrets` or `settings`, `config(k, default=...)` (python-decouple),
  `env(k, ...)` (environs) and `add_argument("--password", default=...)`. Members of an `Enum` class
  are skipped. `credential-shape` reports, anywhere, strings shaped like an AWS key, a GitHub or Slack
  token, a `sk_live_`/`sk-proj-` key, a private key header, a `django-insecure-` key, a URL with
  `user:password@`, a `password=` parameter or a `Bearer`/`Basic`/`Token` value. `secret-in-log`
  reports such a name (not `has_*`/`is_*`; a constant name only when it is a key that is read, as in
  `os.environ["API_TOKEN"]` or `os.getenv("API_TOKEN")`) passed to a logger call, `print`,
  `pprint.pprint`, `sys.stdout.write`, `sys.stderr.write`, `click.echo`, `click.secho`,
  `warnings.warn` or the exception of a `raise`: as an argument, attribute (not a member of a
  `tokenizer`), subscript, `.get("token")`, keyword argument or `extra` entry whose value is not a
  status, in an f-string, `%` or `.format` text, through `:=`, or wrapped in `str()`;
  `token is not None` and `len(token)` are fine. Test files are skipped, as in the other presets. A
  module name used as a key of a documentation table (`'pwd': 'pwd#module-pwd'`) is a false
  positive; add an exception for the file.
- `unordered-query` reports a page of rows taken with no ORDER BY, in main sources: SQL text that
  starts a `select` or `with` and has `LIMIT`, `OFFSET` or `FETCH` with no `order by` at the same
  level (also an f-string or a `+` concatenation, where an interpolated value counts only after a
  comparison or a page keyword) or an `array_agg`/`json_agg`/`jsonb_agg` with no `order by` inside;
  a SQLAlchemy `select(...)` or `query(...)` chain with `limit`, `offset`, `slice`, `fetch` or
  `paginate` and no `order_by` (through a local that holds the statement, and an `order_by` on it
  later in the function counts; a statement passed through a helper is not followed); a Django
  queryset slice (`Order.objects.filter(...)[:20]`, also through a local) on a model the project
  declares whose `Meta` and bases set no `ordering`; `func.array_agg`/`json_agg`/`jsonb_agg` without
  `aggregate_order_by` or `within_group`, and Django `ArrayAgg`/`JSONBAgg` without `order_by` (or
  `ordering`). `limit(1)` on a `select` of only counts or constants and `LIMIT 1` on a constant, a
  count or one `id` of a single table pass; `.first()` and an index (`[0]`) are not reported. It is the counterpart of
  `nitpicker/no-unordered-query` and reads SQL text with a port of
  `shared/rules/queries/sql-order.mts` that the e2e tests check against it.
- `unbounded-query-array` reports, in main sources of a file that imports SQLAlchemy or SQLModel, a
  runtime list passed to `in_`, `not_in` or `notin_`, or to `values(...)` on an `insert(...)`: a
  parameter (unannotated or annotated as a list, set, sequence, iterable or `tuple[X, ...]`; for
  `values` only an annotated one), an attribute of one (`request.ids`, for `in_`), a comprehension, or
  a local made from one with `list`, `set`, `sorted`, `map`, `filter` or a comprehension, when the
  enclosing functions never call `len` on it (or on what it is made from) or test it in an `if`,
  `while`, `assert` or conditional expression, and it is not the loop variable of a loop over a
  chunk or batch helper or a parameter of a function decorated with one. A subquery, a literal list
  and `session.execute(insert(User), rows)` (which SQLAlchemy batches) pass. The counterpart of
  `nitpicker/no-unbounded-query-array`; Django `__in` lookups are not read.
- `io-in-loop` reports a call with the kind `database` or `remote` once per item of a `for`, `while` or
  comprehension, except where the branch always leaves the loop after it (`return`, `raise` or `break`,
  so it runs once), or in the callable of `map(...)`, `filter(...)`, a `sorted`, `min` or `max` key and an
  executor's `map` or `submit`. The kind comes from the imports and client factories of the file
  (`requests`, `httpx`, `aiohttp`, `sqlite3`, `psycopg`, `asyncpg`, `pymongo`, `redis`, `boto3` clients by
  service, `Session` of SQLAlchemy), from the project's own functions (a function has the kinds of the
  calls in its body and of the project functions it calls, so the finding names the path: `fetch_order()`,
  which calls `requests.get()`; calls inside a module-level memo, the branch that tests a `global` name for
  `None` or falsiness and assigns it (or the code after an early return of it), and in a `functools.cache`
  function without parameters, run once per process and are not counted; a call is followed into a nested function, a method of `self`, of a local
  or annotated instance (`client = PriceClient()`, `PriceClient().price()`, `self.client: PriceClient`)
  and a static or class method called through the class), and, where no import tells, from the receiver
  name (`repo`, `db`, `session`, `cursor`, `conn`, `client`, `api`) with a method that reads or writes
  (`find_*`, `get_by_*`, `save`, `execute`, the async Django ORM methods `aget`, `acreate`, `acount` and
  the rest); a Django model's `save()`, `delete()` and `refresh_from_db()` (and `asave()`,
  `adelete()`, `arefresh_from_db()`) are database calls. Value types and exceptions of those libraries
  (CapWords names, anything from their `exceptions`, `auth`, `fields`, `extras`, `types` and `models`
  modules: `HTTPError`, `HTTPBasicAuth`, `Json`, `httpx.URL`, `httpx.Timeout`) are no call; a receiver
  bound to a literal or a builtin container (`{}`, `[]`, `dict()`, `defaultdict`, `Counter`, `deque`) is
  no input or output whatever its name; a resolved client keeps its own kind (an `aiohttp` session's
  `delete` is a remote call, not a database write); the commands of a Redis `pipeline()` and a DynamoDB
  `batch_writer()` are buffered, and only the pipeline's `execute()` is the database call. A
  `database` call is reported also inside `asyncio.gather`, a task group, tasks that are gathered later
  or an executor: running one query per item concurrently is still one query per item, so fetch them
  in one query (`WHERE id IN (...)`, `in_bulk`, `bulk_create`, `executemany`). A `remote` call in those
  concurrent forms is left to `unbounded-fan-out`, which checks the bound, so one remote call has one
  owner. A query function handed to a task group or a thread once per item counts the same way:
  `group.start_soon(find, item)` of AnyIO and Trio, `asyncio.to_thread(find, item)` and
  `loop.run_in_executor(None, find, item)`, when the item reaches the call (a fixed pool of workers that
  all get the same queue is not one call per item). In a sequential loop, or a task awaited at once, it is reported, and the message names a batch endpoint, fixed-size chunks of the items or, without a batch
  endpoint, bounded concurrency (`asyncio.Semaphore` or `CapacityLimiter` inside the task, or a
  `ThreadPoolExecutor(max_workers=n)`). A `message` call (Kafka `send` and `produce`, pika
  `basic_publish`, aio-pika, SQS `send_message`, SNS `publish`, Pub/Sub, NATS, Celery `delay`,
  `apply_async` and `send_task`) is not reported: one publish per item is the protocol. Not reported
  either: a paging loop (the condition reads a variable the body assigns); a retry (a `try` in the loop
  that leaves on success, in its body or its `else`, while its handlers do not raise at their top
  level, and tenacity `Retrying` and `AsyncRetrying` attempts); a loop over chunks (`itertools.batched`,
  `more_itertools.chunked`, `ichunked`, `batched`, a loop variable named or built as a chunk, a
  `range(0, len(items), n)` with a slice of `items`) whose call takes the whole chunk, unless the chunk loop sits inside another loop or the chunks have
  one item; and the mark an outbox relay writes for each row it published. A callback handed to a registration (a signal's `connect`, `threading.Timer`,
  `loop.call_later`, a scheduler's `add_job`) runs later and is judged as its own function, not as part
  of the caller; decorators are not part of the function they decorate.
- `accumulator-copy` reports a name that is rebuilt from a copy of itself on every step, so the work
  grows with the square of the list: a `functools.reduce` callback (a lambda, or a function of the same
  file) that returns `acc + [x]`, `[x] + acc`, `[*acc, x]`, `(*acc, x)`, `{**acc, k: v}` or `acc | {k: v}`,
  and a `for` or `while` loop that assigns the same forms (or `acc += (x,)` on a tuple) to a name bound
  before the loop. `acc + ...` and `acc | ...` count only when the name is proven a list, tuple, dict or set
  (bound to `[]`, `()`, `{}`, `list()` and the like before the loop, a `reduce` initial value, or annotated
  `list[...]`, `tuple[...]`, `dict[...]` or `set[...]`); a numpy array, a pandas object, the result of an
  unknown call, an unannotated parameter, a number or a string is not reported. `acc += [x]` and `acc |= {k: v}` change the object in place and are fine. `sum(lists, [])` is
  ruff's `RUF017`, which the preset already selects, so the script does not report it twice. Ruff's
  `RUF005` suggests `[*acc, x]` for `acc + [x]`, which is still a copy, so it is dropped on the lines
  where `accumulator-copy` reports. A loop that keeps the value of each pass needs a copy per pass and is not
  reported: the name, alone or inside a container or a new object, is appended, added, put or yielded in the loop, or stored under a key or on an object of that pass. It is still
  reported when a comparison picks the pass that keeps the value (`if i == last:`), or when what keeps it is made or
  emptied in the loop.
- `lazy-relation-in-loop` reports a relationship read for each row of a query the same function runs,
  when the query does not fetch it, so each row runs one more query. Django: the models of the project
  give the forward `ForeignKey`, `OneToOneField` and `ManyToManyField` accessors and the reverse ones
  (`order_set`, a `related_name`); the rows come from `Model.objects.all()`, `filter()`, `exclude()` and
  the other queryset methods (directly, in a variable, or wrapped in `list()`); a forward or
  one-to-one accessor counts when it is read, a manager (`order.lines`, `order.tags`) when `all()`,
  `filter()`, `count()` or another query method is called on it; `select_related(...)`,
  `prefetch_related(...)` or `Prefetch(...)` naming it (also `a__b`) or a bare `select_related()` (all
  forward keys) clears it, and `order.customer_id` never loads; the loop may also run over
  `enumerate(...)` of the rows or a refinement of a queryset variable (`orders.order_by("id")`). SQLAlchemy: a `relationship()` (also
  SQLModel `Relationship` and `db.relationship`) with the default or `lazy="select"` strategy, read on the
  rows of `session.scalars(select(M)...)`, `session.execute(select(M)...).scalars()`, SQLModel
  `session.exec(select(M))` or `session.query(M)...`; `.options(selectinload(...))`, `joinedload`,
  `subqueryload` or `immediateload` naming it, at any step of a chained option
  (`selectinload(User.posts).selectinload(Post.comments)` loads both), or another `lazy=` strategy on the
  relationship, clears it; `defaultload`, `lazyload`, `noload` and `raiseload` load nothing. Rows of unknown origin (a
  parameter), `values()` queries, a custom `objects` manager and selects of columns are not reported.
  The read also counts through a project function the row is passed to, as an argument or by keyword
  (`out.append(to_dto(o))`, `[to_dto(o) for o in orders]`, `self.render(o)`) or as the function of
  `map(to_dto, orders)`, up to three calls deep; the finding sits on the call and names the function
  and the relationship. A function that reads only a column (`o.customer_id`) or runs over rows that
  fetch the relationship stays quiet, and a relationship read both in the loop and in the function is
  reported once, at the read in the loop.
- `resolver-query-per-parent` reports a GraphQL field resolver that sends a `database` or `remote` call
  (a project helper that makes one counts, the path named in the message), because a resolver runs once
  per parent and a list of N parents costs N queries that no loop in the code shows. Strawberry: a
  method decorated with `strawberry.field` (also `strawberry.django.field`, `strawberry.federation.field`
  and `strawberry_django.field`) in a class decorated with `strawberry.type` or `strawberry.interface`.
  Graphene: a `resolve_<field>` method, in a file that imports `graphene`, of a class whose base name ends
  with `ObjectType` (`ObjectType`, `DjangoObjectType`, `SQLAlchemyObjectType`, a project base). The parent
  type must be returned as a list in the GraphQL schema: `list[Order]`, `List`, `Sequence`, `Iterable`,
  `Connection` or `ListConnection` of it in the annotation of a Strawberry field or of a field of a Strawberry
  type (also as a string; a function elsewhere that returns `list[Order]` does not count), `graphene.List(...)` (also `NonNull` inside it or a `lambda`),
  `DjangoListField`, a connection field, or the `node` of a connection `Meta`. A type that is only ever
  returned alone (the `Query` and `Mutation` roots, `currentUser`) is not reported. A `DataLoader`
  `load`, `load_many` or `prime`, a read from a `cache`, data already on the parent and tests are left
  alone. One finding is reported for each resolver, on its first such call. A parent list that is
  always tiny takes an `exceptions` entry.
- `remote-call-in-transaction` reports a `remote` call (`requests`, `httpx`, `aiohttp`, `boto3` clients,
  or a project helper that makes one, the path named in the message) inside a transaction scope:
  `with transaction.atomic():` or `@transaction.atomic` (also the imported `atomic`), SQLAlchemy
  `session.begin()`, `session.begin_nested()` and `engine.begin()`, psycopg `conn.transaction()`, peewee
  `db.atomic()`. The scope must also do database work (a database call, `save()` or `delete()` in a file
  that imports `django.db`, `session.add()`, an `INSERT`, `UPDATE` or `DELETE` statement, peewee
  `Model.create()`, `get()`, `save()` or `insert(...).execute()` in a file that imports `peewee`), which
  proves that a connection is held; a bare decorator is not enough. A callback given to
  `transaction.on_commit` and a function defined inside the block run outside it and are not reported.
  The message says the connection stays checked out for the remote latency and names the allowed
  forms: call before the transaction or after the commit, and, when the remote effect must match the
  outcome of the transaction, an outbox row written inside it and sent by a worker.
- `cache-write-in-transaction` reports a cache write inside the same transaction scopes (`with
transaction.atomic():`, `@transaction.atomic`, `session.begin()`, `engine.begin()` and the others
  above): Django `cache` and `caches[...]` from `django.core.cache` calling `set`, `add`, `delete`,
  `set_many`, `delete_many`, `incr`, `decr`, `touch`, `clear`, `get_or_set` or `incr_version`, and a
  redis client (a value built by `redis.Redis`, `redis.from_url`, `valkey` or `pymemcache`, or a name
  with `redis` or `cache` in it) calling `set`, `setex`, `delete`, `hset`, `expire`, `incr` and the other
  write commands. A module-level or instance `dict` counts only when `d[key] = value` stores a value that
  comes from a write in the same block: the result of `Model.objects.create(...)`, `get_or_create(...)`,
  an object passed to `session.add(...)` or saved with `save()`, or a value computed from one. A dict
  filled from a read, a cache read, a callback given to `transaction.on_commit` (it runs after the commit),
  an `after_commit` listener and any write after the block are not reported. The message names the
  allowed form: `transaction.on_commit(...)` in Django, after the block or in an `after_commit` event in
  SQLAlchemy.
- `dataloader-batch-result` reports a DataLoader batch function that does not return one entry per key in
  the order of the keys. Batch functions are the `batch_load_fn` and `batch_load` methods of a class that
  derives from `DataLoader` of `promise`, `aiodataloader` or `strawberry.dataloader` (also through a
  project base), and a function given to `DataLoader(...)` as `load_fn=` or first argument. Reported: a
  `return []` (also `list()` and `()`), except inside an `if` that tests the keys; a dict or dict
  comprehension returned; a comprehension that returns the row itself or an attribute of it (`[row for row in rows]`) over a
  query result (`Model.objects...`, `filter`, `all`, `scalars`, `execute`, `fetchall`, `select`, `query`, also
  through a variable), not over gathered per-key calls; a `Model.objects...` queryset returned; and, in a
  mapping over the keys (a comprehension, `map(lambda key: ..., keys)` or a `for key in keys` loop that
  appends), a subscript `by_id[key]` of the loop variable. A returned variable counts through its single
  assignment. A lookup in a map the function builds from the keys (`{key: [] for key in keys}`,
  `defaultdict`, `Counter`, `dict.fromkeys`, a dict filled in a `for key in keys` loop), a lookup next to a `key in by_id` test or inside a `try` with a handler,
  `.get(key)`, `[None] * len(keys)` and results built by a helper call are not reported. The subject names
  the function, the kind (`lookup`, `empty`, `unmapped`) and the lookup; the message names
  `[by_id.get(key) for key in keys]`. The TypeScript preset has
  `nitpicker/no-dataloader-batch-mismatch` for the `dataloader` npm package.
- `templated-field-used-in-init` reports, in a class that derives from an Airflow operator or sensor
  (`BaseOperator`, `BaseSensorOperator` or another `airflow` class ending in `Operator` or `Sensor`, also
  through a project base) and declares `template_fields` (a literal tuple or list, also built with `*Base.template_fields`, `Base.template_fields + (...)`, a module constant or a `Sequence[str]` annotation, and inherited from project bases; unknown external bases add nothing), any use in `__init__` of a parameter that
  names a template field, or of `self.<field>` after it was assigned: a comparison, `isinstance`, `if not x`,
  `x or y`, `x if x is not None else y`, a call that receives it or an attribute derived from it. The
  value is still the unrendered `"{{ ... }}"` text there, so the check, default or conversion runs on
  the template. The first use of each field is reported with the subject `Operator.field`. A plain
  `self.field = field` (also under another parameter name when the attribute is a template field), logic
  in `execute()` or in a `render_template_fields` override, a parameter that is not a template field, a
  parameter handed to `super().__init__(...)` and a class without `template_fields` are not reported. The
  message names the allowed form: only assign in `__init__`, and do the rest in `execute()`.
- `override-without-super` reports a method or property that replaces a base member without calling `super().<name>`
  (also `super(Cls, self).<name>` and `Base.<name>(self, ...)`) where the base member is one most overrides in the
  project build on. Two sources decide it. A built-in list of contracts is reported on its own:
  `CoordinatorEntity.available` and `async_added_to_hass` of Home Assistant, `save` of a Django `Model` (a call to
  `save_base` counts), `clean` of a `ModelForm`, and `setUpClass` and `tearDownClass` of the Django test cases and
  `APITestCase`; the `setUp`, `tearDown`, `setUpClass`, `tearDownClass`, `asyncSetUp` and `asyncTearDown` of a test
  case count too when a project base class between it and `unittest.TestCase` defines them with a real body (the
  `unittest` hooks themselves do nothing). Every other member is judged by the project's own overrides: for the same
  base member (a project class or an imported library class, resolved through the project's class hierarchy), at least
  five overrides must exist and at least 80% of them call the base member; the overrides that do not are reported.
  Quiet: a base member that is abstract or only returns a constant or does nothing, an override that only raises,
  returns a constant or does nothing, a `staticmethod`, a property setter, a dunder method, test files for the
  majority inference, and classes whose base cannot be resolved to a project class or an imported library class. The
  message names the allowed form: call the base member and combine its result.
- `async-twin-drift` (report-only: its findings print as design notes and never fail the change) pairs an `async def`
  with a plain `def` of the same module or class when the names are `x`/`ax`, `_x`/`_ax` or `x`/`x_async` (the sync
  name has at least 3 characters and an `await_` name is not paired with `wait_`; a property, an overload and an
  abstract method are not paired), and reports what one side has and the other lacks: a parameter name, a caught
  exception type (`CancelledError`, `GeneratorExit` and the stop exceptions are left out), an early return or raise
  guard (`if cond: return`, compared as text after `await` is dropped), and a call. Calls compare by the last name:
  `await self.aload()` equals `self.load()` when the sync side calls `load` or the scope defines it, receivers are
  ignored, and builtins, logging, `asyncio`, `anyio`, `trio`, `concurrent`, `inspect`, `sleep` and executor helpers
  are left out. A pair stays quiet when one twin mentions the other (an async twin that runs the sync one in a thread,
  a sync twin that runs the async one), when the twins share no call, in test files, and for dunder methods. The
  message names what only one side has and the allowed form: the same parameters, guards, handlers and calls on both
  twins, or one shared implementation that both call. A difference that is meant stays as it is: add a
  `python.exceptions` entry for `async-twin-drift` with a reason.
- `remote-call-under-lock` reports a `remote` call inside `with lock:` or `async with lock:` where the
  lock is a `threading`, `asyncio`, `anyio`, `trio` or `multiprocessing` lock or condition assigned in
  the project (also `self._lock`) or a name ending in `lock` or `mutex`, a `filelock.FileLock(...)` or
  a Redis `client.lock(...)`. Every other caller waits for the remote latency while the lock is held.
  A fill-once block is allowed: a remote call under an `if` inside the lock whose test reads state that
  the block then sets (a token refresh `if self._token is None: ... self._token = ...`, a cached
  download `if not os.path.exists(path): ... open(path, "wb")`) makes the other callers wait for one
  request instead of each sending their own, so it is not reported.
- `retry-without-idempotency` reports a write that a retry can run twice. Retry scopes: a function
  decorated with tenacity `@retry`, `retrying.retry`, `backoff.on_exception` or `on_predicate`, or
  `stamina.retry`, or a Celery task with `autoretry_for=` or `retry_backoff=` on its decorator or a
  `bind=True` task that calls `self.retry(...)` (the task body is the retried scope); a
  `for attempt in Retrying(...)` loop (tenacity, `AsyncRetrying`, `stamina.retry_context`)
  and a function given to `Retrying(...)(fn)`; and a hand-written retry loop (a `try` in a loop that
  leaves on success while its `except` goes on). The writes recognized, direct or through project
  helpers (the path is in the message), are the documented API set and nothing else: a Stripe
  `stripe.<Resource>.create(...)` without `idempotency_key=` (also `client.payment_intents.create` of
  `StripeClient`, by the whole resource name: `client.v1.setup_intents.create`, `payment_links`); a library
  callable given to a retrying object is checked with the arguments of that call
  (`Retrying(...)(stripe.Charge.create, amount=1)`); a message publish (Kafka `send` and `produce`, pika
  `basic_publish`, aio-pika, Pub/Sub, NATS, Celery `delay`, `apply_async` and `send_task`, SQS
  `send_message`, SNS `publish`) unless the call, or a value it passes by name, carries a
  `MessageDeduplicationId`, a `message_id` (an AMQP property, a Kafka header) or a Celery `task_id`; and
  SQL text starting with `INSERT` (read like `sql-string-formatting` reads it: through `text(...)`, a
  variable, a concatenation or a project wrapper of a query call) sent through a database call
  (`execute`, `executemany`, `exec_driver_sql`) or a SQLAlchemy `insert(...)` construct, unless it
  has `ON CONFLICT`, `ON DUPLICATE KEY`, `INSERT IGNORE`, `INSERT OR IGNORE`, `REPLACE INTO` or `MERGE` (or
  `on_conflict_do_*` on the construct). An HTTP `POST` alone, an ORM `save()` and any write whose
  contract is unknown are not reported.
- `stale-retry` reports a `commit()` or `flush()` that a retry runs again after a SQLAlchemy
  `StaleDataError` (an optimistic-lock conflict on a `version_id_col`) without reading the row again:
  every attempt sends the object it already had, with the old version, so it fails the same way, or,
  after a `rollback()`, the change is dropped and a later commit loses it. Retry scopes: a `for` or
  `while` loop with a `try` that leaves on success and whose handlers catch `StaleDataError` (alone,
  in a tuple, or as `exc.StaleDataError`) without raising; a function decorated with `tenacity.retry`,
  `retrying.retry`, `backoff.on_exception`, `backoff.on_predicate` or `stamina.retry` whose decorator
  names `StaleDataError` (`retry=retry_if_exception_type(StaleDataError)`); and the loop of a tenacity
  `Retrying` or `AsyncRetrying` that names it. The scope is quiet when it makes any call besides `commit`,
  `flush`, `rollback`, `close` and `sleep`: a `get`, a query, a `refresh`, a helper that receives the session or
  the id, a session or unit of work opened inside the scope, or a call on a unit of work. A handler that raises, a retry that does not name the stale error,
  a file that does not import SQLAlchemy and tests are left alone. A retry that re-reads the row and
  then writes it back without re-applying the change (the lost update) is not reported: the change
  being re-applied cannot be told from the code.
- `dual-write-without-outbox` reports a function that has a database write (a repository, ORM or
  client `save`, `create`, `update`, `delete`, `merge`, `session.add`, `bulk_*`, Django `save()` and
  `delete()` in a file that imports `django.db`, an `INSERT`, `UPDATE` or `DELETE` statement) and a
  different message publish (the message calls above), each direct or through helpers. Only the lowest
  function is reported: a function that calls one helper doing both is not. Publishing from a
  `transaction.on_commit` callback, or after the `with transaction.atomic():` block that holds the
  write, is reported with its own message: it avoids a message for a change that rolls back, but a
  crash right after the commit loses the message. An outbox row (a database write only, published by
  a relay), change data capture and a database-backed queue are the allowed forms and stay quiet; the
  relay itself (a loop over rows read from the database that publishes each row and then writes a mark
  keyed on it, `row.sent = True; row.save()`) is not reported. A callback registered to run later (a
  signal handler, a timer, a scheduled job) is judged as its own function.
- `related-writes-without-transaction` reports a function with two writes that no transaction holds together.
  Django: two writes (`Model.objects.create`, `update`, `delete`, `bulk_create`, `save()` and `delete()` in a file
  that imports `django.db`) to different models outside `with transaction.atomic():` and a `@transaction.atomic`
  decorator; a view is left alone when the project sets `ATOMIC_REQUESTS` to `True`. SQLAlchemy: two writes
  (`session.add`, `session.execute` of an insert, update or delete, `conn.execute`) on a session, connection
  or `with Session(...)` name with a `commit()` between them, or in two separate `session.begin()` blocks. The same
  object written twice, writes in a loop, in an `except` or `finally` body or in exclusive branches, and test and
  migration files are not reported.
- `write-outside-transaction` reports, inside `with session.begin():`, `with engine.begin() as conn:` or
  `transaction.atomic(using=...)`, a write through another session or connection name that the function did
  not create (a parameter or a `self` attribute whose name ends in `session`, `conn`, `connection` or `db`), or a
  Django write on another `using(...)` alias. A session opened inside the block is an independent write and is not
  reported; a repository whose session is not visible is not judged.
- `check-then-write-race` reports a read that decides an insert of the same model without a transaction or a lock:
  a Django `exists()`, `count()`, `first()`, `last()` or `get()` (or a `get` with an `except Model.DoesNotExist`
  that creates) or a SQLAlchemy `query(...)`, `select(...)` or `session.get` read, tested in an `if` directly or
  through the name it was assigned to, followed by `Model.objects.create`, `bulk_create`, `insert(Model)` or a
  `session.add(Model(...))` in the branch or, when the branch exits, after it. `get_or_create` and `update_or_create`,
  `select_for_update()` and `with_for_update()`, a write inside a transaction block or an atomic function and a
  write wrapped in `except IntegrityError` stay quiet. Other ORMs (peewee, Tortoise) and writes through project
  repositories are not judged, because the session they share is not visible.
- `job-item-failure-stops-run` reports, in a Celery task (a `shared_task` or `app.task` function), an APScheduler job
  (a function given to `add_job` or decorated with `scheduled_job`) or the `handle` method of a Django
  `BaseCommand`, a `for` or `async for` loop whose body makes a database or remote call (direct or through
  project helpers) that no `try` with a handler that goes on encloses inside the loop: one item that raises stops
  every later item until the next run. A `try` per item, `contextlib.suppress`, an enqueue-only loop
  (`task.delay(item)` is a message, not I/O), a loop without I/O and a loop over a literal list are not reported; a
  handler that re-raises and a `try` around the whole loop do not isolate the item. A loop in a helper the job calls
  is judged only if the helper is a job itself. dramatiq, rq and arq jobs are not recognized, because the effect
  kinds do not know those libraries.
- `soft-delete-filter-missing` reports a read of a model that the project filters on a soft-delete or visibility
  column in most reads and this read does not. The column is one of `deleted_at`, `is_deleted`, `deleted`,
  `archived`, `is_archived`, `archived_at`, `hidden`, `is_hidden`, `is_visible` or `visibility`, declared on a Django
  model or a SQLAlchemy model (also through a mixin class of the project). A Django model is judged when its
  `objects` manager does not filter (no custom manager, a plain `Manager`, an `as_manager()` queryset); a manager
  whose `get_queryset` mentions the column, or one of unknown origin, leaves the model alone, and so does a
  SQLAlchemy `with_loader_criteria` for the model or a base class. The reads are `Model.objects...` chains and
  SQLAlchemy `query(Model)`, `select(Model)` and `select_from(Model)` statements. A read applies the filter when its
  chain names the column (a keyword such as `deleted_at__isnull=True`, an attribute such as `Model.deleted_at`) or
  calls a project function or method whose body reads the column (`.alive()`); a queryset that is returned
  unfinished, passed to a project function or filtered later in the function is not judged. The rule fires only
  when at least five reads of the model are counted and at least 80% of them filter; the message names the
  column, the helper or column most reads use and the share. Writes, trash, restore, purge, cleanup and admin
  functions, `admin` and `migrations` files and tests are not counted. Joins of a second model and models whose
  class name exists twice in the project are not judged.
  The rule also learns filters from the reads of a Django model, with the same share and count. A boolean flag
  filtered with the same value counts as the project's filter when at least 80% of at least five reads apply it:
  a field whose name is `active`, `is_active`, `enabled`, `is_enabled`, `internal`, `is_internal`, `deactivated`,
  `mirror_dummy` or `is_user_active` (also reached through a relation, `user__is_active=True`), or any
  `BooleanField` of the model; `exclude(flag=False)` counts as the value `True`, and a read that asks for the
  other value is not reported. A queryset or manager method of the project that takes `user` or `request`
  (`restrict(user, "view")`) is a required helper for the reads in views, forms, serializers, API and template tag
  files when at least 80% of those reads call it; only a read in a function that has a user or request in scope is
  reported. `Model.objects.get(...)`, `.first()` and `get_object_or_404(Model, ...)` lookups count as reads. A model
  whose default manager filters in `get_queryset` is not judged, and the message names the flag with its value
  (`active=True`) or the method (`restrict()`).
- `deleted-item-filter-missing` reports a loop, comprehension, generator or `filter` call over a collection of items that carry a deletion or visibility flag (`deleted_at`, `is_deleted`,
  `deleted`, `archived`, `hidden`, `is_visible` and the other names of `soft-delete-filter-missing`, declared on a
  dataclass, pydantic model, plain class, Django or SQLAlchemy model of the project, also through a base class) when
  most iterations over that type skip flagged items. The collection is known from a parameter or a local annotation
  (`list[Item]`, `Sequence[Item]`, `Iterable[Item]`, `set`, `tuple`, `deque`, also optional or quoted), a class
  attribute annotated that way and read as `self.items`, or a project function with such a return annotation.
  An iteration skips flagged items when its loop body, comprehension or call names the flag, when it goes over
  a call of a project function that reads the flag (`live(items)`), or when the collection is typed with a
  narrowed type (`NonDeleted[Item]`, `Live[Item]`). A name that says the collection is narrowed (`visible_items`, `active`, `live`, `non_deleted`) and a name the function reassigns are not judged, and a collection whose name says it includes flagged items (`items_including_deleted`, `with_deleted`) is neither judged nor counted; a plain copy, `sorted(...)` and a dict index builder are not iterations that select items. The rule fires only
  with at least five iterations over the type and at least 80% of them skipping flagged items; undo, redo, sync,
  restore, trash, purge, history, snapshot, export and serialize functions and tests are not counted. Collections
  without an annotation and the rows of a query are not judged (`soft-delete-filter-missing` covers the query).
- `cache-invalidated-on-save-only` reports a Django signal receiver for `post_save` or `pre_save` of a model
  (`@receiver(post_save, sender=Model)`, a list of signals, or `post_save.connect(func, sender=Model)`) whose body
  invalidates a cache: `cache.delete`, `delete_many`, `delete_pattern` or `clear` on `django.core.cache.cache`,
  `caches[...]` or a name ending in `cache`, `cache_clear()` of a function, or a call to a function with
  `invalidate` or `clear` and `cache` in its name; and for which no receiver of `post_delete`, `pre_delete` or
  `m2m_changed` for the same model (or without a sender) invalidates the same cache or calls the same helper
  (also one call deep through a project function). One function connected to both signals is the allowed form.
  A receiver without a sender, one that only writes the cache (`cache.set`), test files and projects that never
  delete a row (no `.delete()` call without arguments, no `DeleteView`, `DestroyModelMixin`, `ModelViewSet` or
  `ModelAdmin`) are not reported. The message names the `post_delete` receiver as the allowed form.
- `signal-receiver-never-connected` reports the receivers of a module whose name has the word `signal`, `signals`,
  `receiver` or `receivers` (`signals.py`, `order_signals.py`) in a project that defines an `AppConfig` and where no
  other non-test module imports it (`from . import signals`, `import app.signals`, `from app.signals import x` or
  `import_module("app.signals")`, in `ready()` or anywhere else). Django only connects a receiver when the module
  runs, so the signal does nothing. A module imported by `models.py` or by `ready()` is quiet. The message names
  the import in `AppConfig.ready()`.
- `database-alias-not-passed` reports work that drops the database alias its function was given, in a project whose
  `DATABASES` setting names an alias other than `default` (a dictionary with two entries or a key other than
  `"default"`, or an assignment to `DATABASES[...]`; a project with one database, or with no `DATABASES` in a
  non-test file, is silent). A function has an alias in scope when it has a parameter named `using` or `db_alias`,
  or a `database` or `connection_name` parameter that it passes to `.using()`, `db_manager()`, `using=`, `connections[...]` or the router (signal receivers and `delete(self, using=None)` overrides included), takes
  `schema_editor` (a `RunPython` function, the alias is `schema_editor.connection.alias`), or reads
  `kwargs["using"]` or `kwargs.get("using")`. In such a function the rule reports a query that runs (an executing or
  writing call such as `count()`, `first()`, `update()`, `delete()` or `bulk_create()`, or a loop, comprehension or
  `list(...)` over it) on `Model.objects` or `Model._default_manager` of a Django model of the project, a model
  taken from `apps.get_model(...)` in the function, `sender`, `type(x)` or `x.__class__`, without `.using(...)` or
  `.db_manager(...)` in the chain; `instance.save()` and `instance.delete()` without `using=` (and `super().save(...)` or `super().delete(...)` in an override that drops its `using` parameter)
  on a model: `self` in a model method, a parameter annotated with a project model, the `instance` of a receiver with a
  project-model sender, or a variable built from a model call or loaded by a model query; and `transaction.atomic()`, `transaction.set_rollback(...)`
  and `transaction.on_commit(...)` without the alias as an argument or `using=`. The argument is compared with the
  alias: `.using(x)`, `.db_manager(x)`, `using=x` or a positional alias that is a string literal or a name other
  than the alias in scope is reported as the wrong alias, while the alias itself, a variable assigned from it or from `router.db_for_*` or `connections[...]`, `instance._state.db`
  and an explicit pin (`"default"`, `DEFAULT_DB_ALIAS`) are the allowed forms. A migration function that returns early
  when the alias is not the default one is not checked for the default-manager helper part. A second query on another manager without `.using(...)` is reported
  even when an earlier one in the function is bound. A queryset that is returned or passed on without running and
  one that is bound later in the function are not reported, nor are tests. The message names the calls that pass the
  alias on. Inside a function given to `migrations.RunPython` the rule also reports a query on a model imported from
  an app's models module (not taken from `apps.get_model(...)`) and a call of a project function that queries the
  default manager of a model, with the `apps.get_model` and `.using(schema_editor.connection.alias)` allowed form.
  This part applies in projects with one database too, because the historical model matters there as well.
- `permission-name-without-app-label` reports a permission name without an app label in a Django project: a string
  literal with no `.` given to `has_perm(...)`, `has_perms([...])`, `user_has_perm(user, ...)` (also by the keyword
  `perm`, `perm_list` or `permission`), `permission_required(...)` from `django.contrib.auth.decorators` (a string
  or a list), the `permission_required` attribute of a class deriving from `PermissionRequiredMixin`, and the lists in the
  `perms_map` of a class deriving from a Django REST framework `DjangoModelPermissions` class. Django compares the
  whole `app_label.codename` string, so a bare codename never matches a global permission and the check is false
  for every user. A name with an app label (`"shop.change_order"`), a `%(app_label)s` template, a permission held
  in a variable, test files and projects that do not import Django are not reported. `has_perm` and `has_perms`
  count only on a user: `user`, `request_user`, `current_user`, any `.user` attribute, or a parameter annotated with a
  `User` type; a class of the project that defines its own `has_perm` and `acl.has_perm(...)` are quiet, and
  `user_has_perm` counts when it comes from Django or a project function calls `has_perm`. When the project imports
  `guardian`, a `has_perm("codename", obj)` call with an object argument is not reported either, because the
  object-permission backend takes the bare codename. The message names the allowed form `app_label.codename`.
- `route-without-auth` reports a route handler without the auth requirement that at least 90% of the project's
  handlers declare, with at least five handlers counted and at least one without it. FastAPI: a function
  decorated `@router.get`, `post`, `put`, `patch`, `delete`, `api_route` or `websocket` on a name assigned from
  `FastAPI(...)` or `APIRouter(...)`; it declares auth with a `Depends(...)` or `Security(...)` default or
  `Annotated[..., Depends(...)]` annotation (directly or through a project alias such as `CurrentUser`), with
  `dependencies=[...]` on the decorator, or through `dependencies=` on its `APIRouter(...)`, on `include_router(...)`
  or on `FastAPI(...)`; a dependency counts as auth when its name has a word such as `auth`, `current`, `token`,
  `permission`, `role`, `login`, `jwt`, `oauth2`, `bearer`, `scope`, `require` or `security`. Django REST framework: a
  class view (a base ending in `APIView` or `ViewSet`) or an `@api_view` function declares auth with
  `permission_classes` (class attribute, also inherited from a project base class, `get_permissions`, or the
  `@permission_classes` decorator); `AllowAny` and an empty list are explicit public choices, and nothing is
  reported when `DEFAULT_PERMISSION_CLASSES` in a settings dictionary or an assignment to `REST_FRAMEWORK["DEFAULT_PERMISSION_CLASSES"]` names a class other than `AllowAny`. Flask:
  a function decorated `route`, `get`, `post`, `put`, `patch` or `delete` on a `Flask(...)` or `Blueprint(...)` name
  declares auth with another decorator whose name has such a word (`login_required`, `jwt_required`), or through a
  `before_request` function of its application that reads auth. Handlers named or routed with words such as login, logout,
  register, token, health, webhook, callback, docs, metrics, status, reset or public, and FastAPI routes with
  `include_in_schema=False`, are public and are not counted. Django function and class views with
  `login_required` or mixins, Flask `MethodView.decorators` and the service-level form (a request id that reaches a
  repository without an access check) are not judged.
- `early-wait-on-started-work` (a broad rule) reports `r = await task` where `task` was started earlier in the same
  block by `create_task`, `ensure_future` or `run_in_executor`, and `r = fut.result()` (or `fut.result(timeout)`) where
  `fut` came from `.submit(...)`, when `r` is first read three or more statements later after statements that do work
  (calls other than accessors, logging, `math` and `json`), do not mention the task and do not return, raise, break or
  continue. While the wait blocks, that independent work does not run; the allowed form moves the wait to where `r` is
  first used. A wait in the body of a `try`, a task named for synchronization (`done_event`, `lock`, `ready`), a result
  that is never read, and test files are left alone. The Java and TypeScript presets run the same check.
- `per-item-cache-growth` (a broad rule) reports a module-level or `self` dict (`{}`, `dict()`, `defaultdict(...)`,
  `OrderedDict()`) that a `for` loop fills with one entry per item (`cache[key] = v`, `cache.setdefault(key, v)`, the
  key built from the loop item) and reads back only for the same item (`cache[key]`, `cache.get(key)`), when every use
  of the dict sits in that loop and nothing removes entries (`pop`, `popitem`, `clear`, `del`). The dict outlives the
  loop, so memory grows with the number of items; it matters when the loop is long and the cached value is large. A dict
  that is returned, passed on, reassigned, listed in `__all__` or read outside the loop, a loop over a literal or a small
  `range`, and test files are left alone.
- `list-used-as-set` reports a list made with `[]` or `list()` (annotated or not, in a function or
  at module level) that gets `append` (or `+=`) and is tested with `in` or `not in` inside a loop, a
  comprehension, a `lambda` passed to `map`, `filter`, `sorted`, `min` or `max`, or a recursive
  function such as a visitor; a list also used by position (`[i]`, `insert`, `pop`, `index`, `sort`,
  `reverse`) or bound twice is left alone. `linear-lookup-in-loop` reports `next(x for x in xs if
x.key == value)` and `any(x.key == value for x in xs)` inside a loop, comprehension or such a `lambda`, where the
  key is an attribute or a constant subscript of the item, the value is not a constant, and `xs` is
  a parameter or a local name bound once outside the loop (not a module or closure name), or a
  `self` attribute that only `__init__` sets,
  and nothing appends to, removes from, sorts or assigns into it. Ruff's `FURB192` reports
  `sorted(xs)[0]` and `sorted(xs)[-1]`, in tests too; the two script rules skip test files. The same rules run as
  `nitpicker/no-costly-collection-form` (TypeScript), `pmd/ListUsedAsSet`, `pmd/LinearLookupInLoop`
  and `pmd/SortForExtreme` (Java) and `kotlin-source/` rules of the same names (Kotlin).
- A collection step whose result is thrown away is Ruff's: the comprehension rules (`C4`, such as
  `C419` for `any([...])`), `PERF` and `RUF015` (`list(xs)[0]` instead of `next(iter(xs))`). The
  same forms run as `nitpicker/no-wasted-collection-step` (TypeScript), `pmd/RedundantStreamStep`
  (Java) and `kotlin-source/RedundantStreamStep` (Kotlin).
- Python has no map collector that fails on a `None` value (the Java `pmd/NullMapValue` rule for
  `Collectors.toMap` and `groupingBy`): `dict` comprehensions and `defaultdict` accept it.
- `streamed-rows-collected` reports a list that collects every row of a streamed query: a loop
  over `qs.iterator()`, `yield_per(...)`, `session.stream(statement)`, `stream_scalars()`,
  `partitions()`, a query run with `stream_results=True` (as `execution_options` on the statement,
  the connection or the `execute` call), a named or server-side cursor, or a name bound to one, that
  appends to a list (`[]` or `list()`, annotated or not) declared before the loop, never cleared in
  it and with no `break` or `return` in the loop, and the same
  collection with a comprehension, `list(...)` or `sorted(...)`. Allowed form: flush a fixed-size
  batch inside the loop and the rest once after it. Test files are skipped. The same form runs as
  `nitpicker/no-collected-stream-rows` (TypeScript) and `pmd/StreamedRowsCollected` (Java and
  Kotlin).
- `unbounded-fan-out` reports `asyncio.gather`, `asyncio.wait` and `asyncio.as_completed` over a
  generator, a list comprehension, `map(f, xs)`, a name bound to one, or a list filled by
  `append` in a `for` loop, and `asyncio.create_task`, `ensure_future`, `tg.create_task` and
  `nursery.start_soon` inside a loop or comprehension, when the coroutine makes a remote call
  (`requests`, `httpx`, `aiohttp`, `urllib3`, `urllib.request.urlopen`, `boto3` clients, OpenAI and
  Anthropic clients) or publishes to a broker (`aiokafka`, `kafka`, `confluent_kafka`, `pika`,
  `aio_pika`, `redis` `publish`, `nats`, Pub/Sub, `paho.mqtt`, SQS, SNS, EventBridge and Kinesis
  through `boto3`) and runs over a collection that is not fixed. The boto3 factories and services are the ones
  `io-in-loop` uses, from one table (`index/clients.py`). The coroutine is resolved when it is a client call, a nested
  or module-level `async def` of the project, a method of the same class or an imported project
  function, up to three calls deep. A client is recognized from its factory (`httpx.AsyncClient()`
  in an assignment or `async with`, also `self.x`), or from a parameter, `self` attribute or
  variable annotated with the library type. Database calls are the business of `io-in-loop`.
  Allowed: an `asyncio.Semaphore`, `BoundedSemaphore`, `Lock`, anyio or trio `CapacityLimiter` or
  `Semaphore`, `aiolimiter.AsyncLimiter` created outside the task and entered in the task body
  (`async with limit:`); a parameter annotated with one of those types, or one the caller passes a
  limiter it created; a parameter or imported name whose name ends in `sem`, `semaphore`, `limit`,
  `limiter`, `throttle`, `throttler`, `capacity` or `gate`; an `await gate.acquire()` on such a
  limiter or a `gather` that drains a window inside the loop; a literal or constant collection,
  the members of an `Enum` class of the project, a slice or `islice` with an explicit size, and
  chunks from `batched`, `chunked`, `chunks` or `partition_all` with a size; a parameter annotated as
  a tuple of fixed length (`tuple[str, str]`) and not assigned again; a non-empty literal list, tuple,
  set or dictionary without unpacking under an upper-case name that another module of the project binds,
  when nothing in the project assigns or grows that name a second time; and a collection whose length an
  earlier `if` checks and leaves with `return` or `raise` (`if len(urls) > MAX: raise ...`, `>=` or
  mirrored, alone or one side of `or`), when the function does not assign the name or an item of it, or
  call a method that grows it, after the check. A written limit counts when it can be worked out and is
  from 2 to 100 (101 with `>=`); one the script cannot read, such as a parameter or a call, counts too,
  and arithmetic it cannot work out, `sys.maxsize`, infinity and another collection's `len` do not.
  A worker pool is
  bounded by its count: `range(workers)` and `range(3)` pass, while `range(len(xs))` stays a
  fan-out over `xs`. A semaphore created inside the task, or a limit constant that nothing
  acquires, bounds nothing. `asyncio.to_thread` and `loop.run_in_executor(None, ...)` run on the
  default thread pool, which has a fixed size, so they are not reported. Test files are exempt.
  Limits: an unannotated `client` parameter, a callable wrapped in `functools.partial` and a
  library outside the list are not recognized, a limiter is recognized from an unannotated
  parameter or import by its name only, and a collection that is small in practice but not by
  construction is reported; lift such a path with a `python.exceptions` entry.
- `cleanup-skipped-on-failure` reports cleanup that stops at the first failed release. In a function named
  `close`, `aclose`, `__exit__`, `__aexit__`, `dispose`, `destroy`, `shutdown`, `stop`, `teardown` or `disconnect`,
  a unittest or pytest teardown (`tearDown`, `teardown_method`, `pytest_sessionfinish`, ...) and the part of a
  `@pytest.fixture` generator after its `yield`, a statement that calls `close`, `aclose`, `disconnect`, `destroy`,
  `shutdown`, `stop`, `terminate`, `unsubscribe`, `dispose`, `quit` (awaited or not) and is followed
  in the same block by a release of a different resource or a reset of other state (`self.x = None`, an empty collection, `.clear()`, `del`). It
  also reports `asyncio.gather(...)` over two or more releases, or over a generator of releases, without
  `return_exceptions=True`. A release inside `try`, `with` or `ExitStack` is not a statement of that block.
  Allowed: `contextlib.ExitStack` or `AsyncExitStack` with one `callback` per release, `try`/`finally`,
  `gather(..., return_exceptions=True)` followed by a raise of the first failure. Steps on the same object do not
  count (`writer.close()` then `await writer.wait_closed()`, `sock.shutdown()` then `sock.close()`,
  `pool.shutdown()` then `self.pool = None`).
- `reset-skipped-on-failure` reports a set-and-reset pair whose reset is skipped when the code between them raises, so
  the state stays set for every later call. In a function decorated with `contextlib.contextmanager` or
  `asynccontextmanager` (production code only), a `yield` that is not inside a `try` with a `finally` (or with an
  `except BaseException`, `except Exception` or bare `except`) is followed, in the same block, by a statement that
  undoes something done before it: `var.reset(token)` for a `token = var.set(...)`, an assignment to an attribute,
  subscript or `global` name that was assigned before the `yield` (or saved with `old = target.attr`),
  `removeHandler`, `remove`, `discard`, `unregister`, `unsubscribe` or `disconnect` of the same receiver and arguments
  that an earlier `addHandler`, `add`, `append`, `register`, `subscribe` or `connect` set up, and `close`, `aclose` or
  `release` of a name assigned from a call before the `yield`. In any other function, the same pairs are reported when
  a call sits between the two steps in one block and the reset is not in a `finally`; there only the saved-value form
  (`old = target.attr` ... `target.attr = old`) counts as an assignment pair, the open and close pair is not read
  (unclosed resources have their own rules), and a receiver that is a local or a parameter of the function (a
  `visiting` set, a `path` list) is skipped, so only module, class and `self` state, context variables and other
  process-wide state are reported. A status field that moves forward (`job.state = "done"`) is not reported. A
  lifespan function (named `lifespan`, with `app` as first parameter or passed as `lifespan=`) is not reported,
  because the framework never throws into it. Pytest fixtures, generators that are not context managers and test files
  are not reported. Allowed: `try: yield` with the reset in `finally:`, an `except BaseException:` that resets and
  raises again, `ExitStack.callback`, and a class with `__exit__`. A reset in an `except Exception` handler that does
  not reset is not told apart from one that does, so that form stays quiet.
- `except-misses-raised-exception` reports a `try` whose handlers list some of the exceptions a call in its body
  raises and miss another one, so the missed one escapes as a crash. Production code only. Only two library calls are
  known: `json.loads`, `json.load` and a `.json()` call on a name ending in `request`, `response`, `resp` or `req`
  need `ValueError` (the base of `JSONDecodeError` and `UnicodeDecodeError`, and a bare `ValueError` for an over-long
  number), so `except JSONDecodeError` alone or `except (JSONDecodeError, UnicodeDecodeError)` is reported; and
  `datetime.timedelta(...)` with a non-constant argument needs `OverflowError` when the handler lists `ValueError` or
  `TypeError` (a huge number from user input). A call is reported only when a handler names an exception of the call's
  own family, so a handler for an unrelated `KeyError` is left alone. `with contextlib.suppress(...)` is read like a
  handler. Not reported: `except Exception`, a bare `except`, a base class that covers the exception, handlers that
  only re-raise with a bare `raise`, a handler tuple kept in a module constant, every other call (the rule does not
  know what other library or project functions raise, so it reads no project function), and the rare exceptions of the
  standard library (`RecursionError`, `MemoryError`, `OverflowError` of `datetime`). The message names the missed
  exception and says to catch the common base (`except ValueError`).
- `assert-on-external-state` reports an `assert` in production code (test files are skipped) that checks a value the
  function read from outside the process or from state another actor can change: when it is missing the request or job
  crashes with an `AssertionError`, and `python -O` removes the check. ruff `S101` stays unselected because `assert`
  is the pytest API; this rule is narrower. The asserted form is `assert x`, `assert x is not None`, `assert x.attr`
  or `assert x.attr is not None`, or a `.get(...)` call asserted directly. It is reported when `x` has a single
  binding in the same function, before the assert, from a dict or cache read (`cache.get(key)`, `payload.get("item")`
  on a receiver whose name says it holds configuration, environment, request, session, cache, payload, response, body,
  metadata, params, headers, query or parsed data; not a Django `objects.get`, which raises, not a `get` with a
  default other than `None`, not a module or instance registry (`HANDLERS.get(kind)`, `self._registry.get(kind)`) and
  not a dict the function filled itself), a query row (`.first()`, `.one_or_none()`, `.scalar_one_or_none()`,
  `.fetchone()`, `.scalar()`; a `select count(...)` is never null and is skipped), or a subscript of a name such as
  `payload`, `response`, `body`, `metadata`, `params` or `headers`. For `x.attr`, it is reported when `x` is an
  instance of a project model (a parameter annotated with the class, or the result of `Model.objects.get`, `.first()`,
  `.last()`, `session.get(Model, ...)` and the like) and `attr` is a nullable field (`null=True` in Django, a
  `Mapped[... | None]` or `Mapped[Optional[...]]` column in SQLAlchemy), or when `x` is the result of an HTTP or SDK
  client call (`requests`, `httpx`, `aiohttp`, `.json()`, or a call on a receiver with `client`, `api` or `http` in
  its name). Allowed: an explicit `if x is None: raise ...` or `return` (an assert after such a guard on the same name
  is quiet), an `assert` on a value the function built, and a name bound twice. Framework getters documented to return
  `None` are not recognised by name, because there is no list of them to read. The message names the guard forms.
- `warning-filter-in-function` reports a call to `warnings.catch_warnings`, `warnings.simplefilter`,
  `warnings.filterwarnings` or `warnings.resetwarnings` (also imported by name) inside a function body in production
  code. The filters are process-wide, so with several threads one thread's restore undoes another's filter and
  warnings are lost or shown at random, and saving and restoring them costs time on a hot path. A `simplefilter` or
  `filterwarnings` call inside a `with warnings.catch_warnings():` block is covered by the finding on the
  `catch_warnings` call. Not reported: filters at module level or under `if __name__ == "__main__":`, a function named
  `main` in a module with a main guard, a `__main__.py` module, a function that `[project.scripts]`,
  `[tool.poetry.scripts]`, `gui-scripts`, `entry-points`, `setup.cfg` or `setup.py` publishes, any function called
  from the `if __name__ == "__main__":` block, a Django `BaseCommand.handle`, functions nested in an exempt entry, a
  `click` or `typer` command, test files, `conftest.py` and test support folders (`testing`, `fixtures`, `mocks` and
  the like), and `pytest.warns` and `filterwarnings` marks. The message names the allowed form.
- `exit-status-zero-on-failure` reports a command-line failure path that exits with status 0, so scripts and CI jobs
  treat the failure as success (production code only). Reported: `raise SystemExit`, `raise SystemExit()`,
  `raise SystemExit(0)` or `SystemExit(None)`, `sys.exit()`, `sys.exit(0)`, `exit()` and `quit()` inside an `except`
  block, or as the statement right after an error written to stderr (`print(..., file=sys.stderr)`,
  `click.echo(..., err=True)`) or logged with `error`, `exception`, `critical` or `fatal`. In a command (a function
  decorated with `click`, `typer` or a `command`, `group` or `callback` decorator, a function registered with
  `parser.set_defaults(func=...)`), a `subprocess.run`, `subprocess.call` or `os.system` call without `check=...`
  whose result is dropped, a `subprocess.run` result whose `returncode` or `check_returncode` is never read, and a
  `subprocess.call` or `os.system` result that is never used; and an `if not result.success:` (or `ok`, `succeeded`)
  whose failure branch only prints or logs. Not reported: `SystemExit(1)`, `SystemExit("message")` (it exits with 1),
  `sys.exit(1)`, an exit code taken from a variable or call, `click.ClickException`, a zero exit on the success path
  or after a plain message, an `except` that only handles `KeyboardInterrupt`, `SystemExit`, `BrokenPipeError`,
  `EOFError`, `click.Abort`, `Exit`, `CancelledError`, `ImportError` or `ModuleNotFoundError`, a function registered
  with `signal.signal` or `add_signal_handler`, an `if not result.success:` branch when the function later exits,
  raises or returns with a value that mentions the flag (`sys.exit(0 if result.ok else 1)`), and test files. The
  status field of a result (`result.status`) is not read, because its meaning differs between clients. The message
  names the allowed forms.
- `pending-unsettled-on-close` reports a close that clears pending futures without failing them. In a class
  with a `close`, `aclose`, `__exit__`, `__aexit__`, `dispose`, `destroy`, `shutdown`, `stop` or `disconnect`
  method, an attribute that is a dict, list or set of futures (a `create_future()`, `Future()` or `Deferred()`
  value stored in it, or a `Future` or `Deferred` annotation) must be failed or cancelled by a close method or
  a method it reaches: `set_exception`, `cancel`, `set_result`, `reject` or `resolve` on each entry, or the
  attribute passed to a call, or the attribute (or a local alias of it) iterated or looped on with `while self._pending:` around a settle call. A `.clear()` alone leaves every awaiting caller waiting forever. Allowed: fail
  each future, then clear.
- `handle-unreleased-on-close` reports a timer or signal handler that a class never releases in its close. In a
  class with a `close`, `aclose`, `__exit__`, `__aexit__`, `dispose`, `destroy`, `shutdown`, `stop` or
  `disconnect` method, a method outside the close path that calls `loop.call_later`, `call_at` or `call_repeatedly`
  (`call_soon` fires once and returns no handle that needs cancelling), creates a `threading.Timer`, or calls `add_signal_handler` is reported unless a close method (or
  a method it reaches) calls `cancel` or `stop` on the `self.` attribute that holds the handle, or
  `remove_signal_handler`, or when a collection that holds the handles is iterated and cancelled in close, the
  attribute (or a local alias of it) is handed to a helper such as `cancel_all(self._t)`, or the handle is a
  local that the same method cancels or joins. A handle that is stored nowhere is reported. Allowed:
  `self._handle = loop.call_later(...)` with `self._handle.cancel()` in close. `functools.lru_cache` on methods is
  left to ruff `B019`.
- `cached-rejection` reports a task or future cached on an attribute that keeps its failure. An attribute of a
  class that gets `asyncio.create_task`, `ensure_future`, `create_future` or `Future(...)` and is returned (or
  awaited) is reported when no `except` handler or `add_done_callback` callback sets it back to `None` (a `setattr(self, name, None)` inside a callback is not read, so it is reported until written as an assignment), and
  the clearing is reported when it does not compare the attribute with the attempt (`is attempt`). It also reports
  `functools.cache` or `lru_cache` on an `async def`, which caches the coroutine object, so the second call
  awaits an already awaited coroutine. Allowed: `attempt = asyncio.ensure_future(...); self._connection = attempt`
  and `except Exception: if self._connection is attempt: self._connection = None; raise`. `lru_cache` on a
  method is left to ruff `B019`.
- `unbounded-collection` reports a long-lived collection that is only added to. In a class with a `close`, `aclose`,
  `__exit__`, `dispose`, `destroy`, `shutdown`, `stop` or `disconnect` method (a class with a lifecycle is the long-lived
  one), an instance attribute (or a class attribute, or a dataclass field with `default_factory`) that is a `dict`, `set`, `list`, `defaultdict`,
  `OrderedDict` or `Counter`, that a method other than `__init__`, `init*`, `register*`, `setup*`, `configure*` or `on*init*`
  adds to (`[key] =`, `append`, `add`, `setdefault`, `update`, `extend`, `insert`) with a non-literal key, is reported
  when no method of the class deletes, pops, discards, clears, reassigns (also in a tuple assignment such as
  `out, self.d = self.d, {}`) or passes the attribute, or a local alias of it, to a call, and
  none reads its `len`. Allowed: remove the entry when its request, session or run ends, bound it, or key a
  `weakref.WeakKeyDictionary` by the object. `functools.lru_cache(maxsize=None)` on a method is left to ruff `B019`.
- `task-outlives-resource` reports a resource that a `with` or `async with` opened inside a task
  group closes while a child task can still use it. Task groups are `trio.open_nursery()`,
  `anyio.create_task_group()` and `asyncio.TaskGroup()` (also through import aliases and a group
  held in a local variable, `tg = anyio.create_task_group()` then `async with tg:`). The resource is
  the name an inner `with ... as name` binds, and it is handed over when it is a positional
  argument of `start_soon` or `start` (`nursery.start_soon(consume, handle)`), a bound method
  (`start_soon(handle.serve)`), a `lambda`, `functools.partial` or local `def` that captures it
  (a parameter or a local rebinding of the same name is not a capture), or an argument or receiver
  of the coroutine passed to `create_task` (`group.create_task(use(handle))`). A task assigned to a
  name that is read again inside the `with` block (`await task`, `asyncio.wait([task])`) is
  accepted, since the parent waits for it. Inside a plain `with res:` or `with open(...) as res:`
  block, `asyncio.create_task(use(res))` or `asyncio.ensure_future(...)` as a statement is
  reported when the task is discarded or its variable is never read before the block ends. The
  allowed forms are a `with` that encloses the whole group, a resource opened inside the child, and
  awaiting the task before the block exits. Ownership is modeled explicitly rather than inferred:
  only the resource itself counts, so a value derived from it (`handle.name`, `handle.read()`,
  `stack.pop_all()` for an `ExitStack` that moves ownership) is not reported, and neither is a
  helper that is given the resource under another name; cancel scopes, timeouts and task groups
  opened inside a group are not resources; keyword arguments such as `name=` are not passed to the
  child; a task that is returned, collected or handed to another function is not tracked. A helper
  that takes ownership and closes the resource itself is not recognized, and neither is a parent
  that waits on an event instead of the task: open the resource in the child, or add a reviewed
  `python.exceptions` entry. A group held in an attribute (`self.group`) is not followed. The
  group-scoped form follows the documented flake8-async ASYNC111 behavior, extended to
  `asyncio.TaskGroup` with explicit lifetime modeling; Ruff 0.16.8 and 0.16.9 have no ASYNC111, and
  no flake8-async code is used. The identity is the resource name, the method and the enclosing
  function. Ruff's `RUF006` reports the discarded `asyncio.create_task(...)` statement for its own
  reason (the task can be garbage collected) and keeps its own finding.
- `unclosed-inline-resource` covers what ruff's `SIM115` leaves out: a file, URL, archive, socket
  or database handle opened and used in the same expression, with no `with` (the receiver of a
  call, an argument or a `for` source). Checked in ruff 0.16.9, `SIM115` reports `open`, `io.open`,
  `codecs.open`, `gzip.open`, `bz2.open`, `lzma.open`, `tarfile.open`, `shelve.open`, `dbm.open`,
  `tempfile.TemporaryFile`, `tempfile.NamedTemporaryFile` and `Path(...).open()` outside `with`,
  also inline (`json.load(open(path))`), but not in a `return` statement
  (`return open(path).read()`), and never `urlopen()` or `.open()` on a path held in a name. So the
  script reports those openers only in a `return`, and these everywhere: `zipfile.ZipFile`,
  `tarfile.TarFile`, `os.fdopen`, `socket.create_connection`, `sqlite3.connect`,
  `urllib.request.urlopen` (not over `io.BytesIO`, `io.StringIO` or `":memory:"`), and `.open()` on
  `Path.home()`, `Path.cwd()`, a `path / "name"` or a name annotated or assigned as a `Path` in the
  same function. An argument counts only when the call reads the handle and keeps nothing (`load`,
  `safe_load`, `full_load`, `copyfileobj`, `read_file`, `file_digest`, `parse`, `iterparse`), since
  a response, a wrapper class or a collection that takes the handle owns it
  (`StreamingResponse(open(path, "rb"))`). Wrapping in `io.TextIOWrapper` or `gzip.GzipFile` moves
  the check to the wrapper; `contextlib.closing`, `ExitStack.enter_context`, `.close()`, a `return`
  of the handle itself and an assignment pass. `os.scandir` is left out: its iterator closes itself
  when a loop runs it to the end. CPython closes the handle when the last reference goes, so
  the leak is the PyPy one and the exception one (a traceback keeps the frame and the handle), plus
  a `ResourceWarning` when warnings are on (`-X dev`, pytest). `with sqlite3.connect(path)` only
  commits, so its message names `contextlib.closing(sqlite3.connect(path))`. Not in tests.
- `unshielded-cleanup-await` follows the documented flake8-async ASYNC102 behavior for Trio and
  AnyIO, which cancel again at every checkpoint of a cancelled scope: an `await`, `async with`,
  `async for` or async comprehension inside `finally:` or inside a handler for `trio.Cancelled` or
  `anyio.get_cancelled_exc_class()` (import aliases, tuples and names bound once by assignment
  included, such as `cancelled = anyio.get_cancelled_exc_class()`) can be cancelled before the
  cleanup finishes, so the resource may never be released. The check runs only in a module that
  shows Trio or AnyIO cancellation semantics: any import of `trio`, or for AnyIO a use of
  `anyio.create_task_group`, `anyio.CancelScope`, `anyio.move_on_after`, `anyio.fail_after`,
  `anyio.run` or `anyio.get_cancelled_exc_class`, so a module that imports `anyio` only for
  `to_thread` or `Path` is not checked. It reports the first checkpoint per block and allows it
  inside a `with` that sets `shield=True` (a literal, or a name bound once to `True`) in a
  `trio.CancelScope`, `trio.move_on_after`, `move_on_at`, `fail_after`, `fail_at`,
  `anyio.CancelScope`, `anyio.move_on_after` or `anyio.fail_after`, called in the `with` or held in
  a variable (`scope = trio.CancelScope(shield=True)`, then `with scope:`), in the block or around
  the `try`. The message recommends `CancelScope(deadline=..., shield=True)`, because a shield
  without a deadline can hang shutdown on a stuck close; such an unbounded shield is allowed, and
  the deadline is not checked. `move_on_after(5, shield=True)` and `fail_after` need Trio 0.27 or
  later for the `shield` argument. `trio.aclose_forcefully(...)` and the
  `cancel_shielded_checkpoint()` helpers cannot be interrupted and are allowed. A shield set after
  the scope is created (`scope.shield = True`) is not followed, and `except BaseException` and bare
  `except:` handlers are not treated as cancellation handlers, because the evidence that they catch
  a cancellation is missing. asyncio cancels a task once (`CancelledError` is raised at the `await`
  that is waiting, and later awaits run normally unless the task is cancelled again), so the Trio
  assumption does not carry over: modules without that evidence are not checked. `asyncio.shield`
  is not a scope: it protects the inner task but the shielding `await` is still interrupted, and
  its inner task must stay referenced; neither is modeled. Ruff 0.16.8 (the version pinned in
  `.github/python-e2e-constraints.txt`) and 0.16.9 have no ASYNC102, and no flake8-async code is
  used. The identity is the checkpoint, the block and the enclosing function.
- `timeout-scope-path-without-checkpoint` reports a timeout or cancel scope in production code
  whose body suspends on some paths but also has a path that runs real work without reaching a
  checkpoint, so the deadline cannot interrupt that path (the semantics of flake8-async
  ASYNC912/ASYNC913, which Ruff does not implement). The scopes are `trio.move_on_after`,
  `move_on_at`, `fail_after`, `fail_at`, `trio.CancelScope`, `anyio.move_on_after`,
  `anyio.fail_after`, `anyio.CancelScope`, `asyncio.timeout` and `asyncio.timeout_at` (import
  renames and module aliases included; `with` and `async with`), and `asyncio.wait_for` of a call
  to a coroutine defined once, undecorated, at module level of the same file (the coroutine body is
  the scope). A `CancelScope(shield=True)` without a `deadline` is not a timeout and is skipped.
  A checkpoint is an `await` that can suspend, `async for`, `async with` (and async comprehensions);
  a `yield` is not one (as in flake8-async, the consumer of an async generator decides when it
  resumes, so the scope's deadline cannot interrupt the code before the `yield`);
  the path analysis follows `if`, `match`, `for`, `while`, `try`/`except`/`else`/`finally`,
  `return`, `break` and `continue`, and `raise` ends a path. An `await` of a coroutine defined in
  the same module whose body never suspends is not a checkpoint. A path is reported only when it
  runs a call that is not on a short list of cheap ones: builtins such as `len` and `sorted`, a
  constructor of a class the module defines or imports (`Response(cache[key])`, `Decimal(1)`, not
  a client such as `requests.Session()`), a method of a string literal (`", ".join(parts)`), and
  container and bookkeeping methods (`append`, `pop`, `get(key)`, `join(parts)`, logger methods,
  `start_soon`, `create_task`). A method is cheap only on a receiver that is not an imported module
  (`os.remove`, `requests.get`, `logging.info`), not a client the module creates or imports
  (`session = requests.Session()`), and not an I/O owner the `io-in-loop` rule recognizes
  (`self.repo.find`, `db.query`); `get()` without a key or with a `True` block flag (a blocking
  queue) and `join()` without an argument or with a timeout (a thread) count as work, and so does
  `result()` (a future). A branch that only logs or returns a cached or built value is allowed. The allowed forms are to await the slow work
  (`await asyncio.to_thread(work)`, `await trio.to_thread.run_sync(work)`,
  `await anyio.to_thread.run_sync(work)`), an explicit checkpoint before it
  (`await asyncio.sleep(0)`, `await trio.lowlevel.checkpoint()`), or moving the path out of the
  scope. Overlap with Ruff: a `with` scope that contains no checkpoint at all is Ruff's `ASYNC100`
  and is never reported here (the rule requires at least one checkpoint in the scope), so the
  two never report the same scope. `asyncio.wait_for` is not a `with` scope and `ASYNC100` does
  not look at it, so `wait_for` of a coroutine whose body never suspends is reported here. Test files are not checked. The identity is the scope and the
  first offending call. Limits: only calls resolved by name are judged, a callee imported from
  another module is assumed to be a real call but not to suspend, a loop is unrolled four rounds,
  and a scope held in a variable (`scope = trio.move_on_after(5)`, then `with scope:`) is not
  followed.
- `todo-without-issue` reports `TODO`, `FIXME`, `XXX` and `HACK` (in comments and docstrings) when the
  marker is in capitals, at the start of the comment or followed by `:` or `(`, and has no
  issue reference after it on its line (up to the next marker): `#123`, a key such as `PROJ-123` (not `SHA-1`, `UTF-8`, `RFC-7231` and
  similar standards) or an `http(s)` link. Each marker is judged on its own, so a second marker in the
  same comment needs its own issue. Prose that mentions the word (`todo lists`, `Todo list items`,
  `Hack to ...`, `the list of TODO items`) is not a marker. The Kotlin preset's `ForbiddenComment`
  follows the same rule (plus `STOPSHIP`); `shared/naming/test-support/task-marker-cases.json` is the table both are
  tested against. `TD` and `FIX` from ruff are not used, because they ask for an author and a date.
- `swapped-arguments` reports a call that passes a plain name (or `self.name`) equal to another parameter of
  the callee, ignoring leading underscores and case, while that parameter's own slot gets a different name:
  `_pipe(pipe, docs, kwargs)` for `def _pipe(docs, proc, kwargs)` says "`docs` is passed as `proc` and `pipe` as
  `docs`; did you swap them?". The callee must be found in the project: a function of the same module, a
  function imported from a project module or a method called on `self` or `cls`; production files only.
  Keyword arguments, arguments that are not plain names, a starred argument and everything after it, a callee
  with a decorator other than `staticmethod`, `classmethod`, `override` or `abstractmethod`, and parameters
  that were not given are not reported. Single-letter names (`swap(a, b)`), names that differ only by a
  number or a letter suffix (`x1`/`x2`, `point_a`/`point_b`) and the pairs `left`/`right` and `lhs`/`rhs`
  are interchangeable and stay quiet; `max` passed into `min` is reported. A pair is reported when the two
  arguments are exchanged (`clamp(value, max, min)`), or when a name moved to a later slot, the argument in
  its own slot is not named like any parameter (`_pipe(pipe, docs, kwargs)`) and the two parameters take
  different things: their annotations differ, or the function calls one of them and not the other. A name that
  moved to an earlier slot (`step(cur, next)` for `step(prev, cur)`), a moved constant (`OPTIONS`), a recursive
  call (`walk(child, node)`) and a question that the same function also asks the other way round (`references(a, b) and references(b, a)`, both
  as conditions) are not reported.
  A called name that is a parameter of or assigned in an enclosing function is not the project function. The
  first parameter is skipped only for a method called through `self` or `cls` (not a `staticmethod`). One report per swapped pair. The allowed form is the arguments in the order of the parameters, or passed by keyword. The same form
  runs as `nitpicker/no-swapped-arguments` (TypeScript and JavaScript) and Error Prone
  `ArgumentSelectionDefectChecker` (Java).
- `tri-state-boolean` owns every nullable boolean: `bool | None`, `None | bool`, `Optional[bool]` and
  `Union[bool, None]` (also as a string, inside `Annotated`, `Final` or `ClassVar`) on a parameter, a
  return value, a class or module field and a `self.x: bool | None` attribute. `boolean-flag-parameter`
  reports only a plain `bool` parameter, so a parameter is never reported by both. A union with
  another type (`bool | str | None`) is not a tri-state boolean. Local variables, type aliases,
  overloads, `@override` methods, a method that overrides a base class of the module or whose base
  comes from another module (the base fixes the signature; name `@override` on it), the protocol hooks
  `__exit__`, `__aexit__` and `eof_received`, `pytest_*` hooks and test files are skipped. Fields of
  data that is mapped from outside are skipped too: a class that derives from a pydantic
  `BaseModel` or `BaseSettings`, `SQLModel`, a Django `Model`, a SQLAlchemy `DeclarativeBase` or
  `Base`, `Document`, `Schema` or `TypedDict` (also through a base class of the module). The allowed
  form is an enum that names the third state (`Consent.UNKNOWN`), or a keyword-only `bool` with a
  default (`*, urgent: bool = False`) when `None` only meant false.
- `orm-schema-sync` (the Python counterpart of the Spring rule `spring/ddl-auto`) reports schema
  changes the ORM makes while the application runs: SQLAlchemy and SQLModel `metadata.create_all`
  and `drop_all` called or passed (`conn.run_sync(Base.metadata.create_all)`) inside a function
  (at module level, `import-time-effect` reports it), `db.create_all()` and `db.drop_all()` in a
  project that imports `flask_sqlalchemy`, Tortoise `register_tortoise(..., generate_schemas=True)`
  and `Tortoise.generate_schemas()`, Peewee `create_tables`/`create_table` in a project that imports
  `peewee` or `playhouse`, and Pony `generate_mapping(create_tables=True)`. An `if` around the call
  does not lift it: the schema still changes in every other environment. Skipped: tests,
  `conftest.py` and test support files, Alembic migrations (a module that imports `alembic`, or
  under a `migrations`, `versions` or `alembic` folder), and one-off entry points: a block under
  `if __name__ == "__main__":` and a function decorated as a CLI command (`@click.command()`,
  `@app.cli.command()`, Typer's `@app.command()`). The allowed form is a migration (Alembic, Django
  migrations, Aerich).
- `orm-query-logging` (the counterpart of `spring/unsafe-diagnostics`) reports SQLAlchemy and
  SQLModel `create_engine`, `create_async_engine` and `engine_from_config` with `echo=True`,
  `echo="debug"` or an `echo` set by a condition, `engine_options={"echo": True}`,
  Flask-SQLAlchemy `SQLALCHEMY_ECHO` on (assignment, `app.config[...]`, `config.update(...)` or a
  dict key), `logging.getLogger("sqlalchemy")` or `"sqlalchemy.engine"` set to `INFO` or `DEBUG`,
  the `peewee`, `tortoise.db_client` and `django.db.backends` loggers set to `DEBUG`, and the same
  levels in a `LOGGING` dict (also as `"DEBUG" if DEBUG else "INFO"`). A value the check cannot
  resolve, such as `echo=settings.DEBUG`, is not reported. The allowed form logs slow queries only
  (SQLAlchemy cursor events, or the database's slow-query log).
- `in-memory-query` (the counterpart of the Spring rule `pmd/SpringDataFilterInQuery` and of
  `nitpicker/no-in-memory-query`) reports query rows loaded only to be counted, filtered, sorted or
  aggregated in Python. A query result is a Django queryset (`Model.objects` followed by `all`,
  `filter`, `exclude`, `order_by` and the other queryset methods, or `in_bulk`) or a SQLAlchemy
  `.all()` list (`session.query(Model)`, `session.scalars(select(Model))`,
  `session.execute(select(Model)).scalars()`, Flask-SQLAlchemy `Model.query`), used directly or
  through a local that the function assigns once and reads once, outside a loop or a nested
  function. It is reported when that one use is `len()`, `bool()`, `not` or a truth test (use
  `.count()` or `.exists()`); a comprehension with an `if`, `filter()`, `any()`, `all()` or
  `next()` (use the query's filter); `sorted()`, `.sort()`, `max()` or `min()` with a `key`
  (use `order_by`); or `sum()`, `max()`, `min()` or `Counter` over the rows (use `aggregate`,
  `annotate` or `func.sum` with `group_by`). Conditions, keys and aggregated values may only read
  columns that the project declares on the model (Django fields, SQLAlchemy `Mapped`,
  `mapped_column` and `Column`, SQLModel table fields, including those of base classes) and
  compare them with constants, parameters and locals; a property, a method call, a model the
  project does not declare, and a value computed per row leave the code alone. A count needs a
  model the project declares or one imported from a `models` module (`django.contrib.auth.models`).
  `for` loops over the rows, `itertools.groupby` and `defaultdict` grouping are not followed.
  Tests, a Django `tests.py` and `migrations` folders are skipped. A small fixed lookup table that
  is meant to be loaded whole takes an `exceptions` entry.
- `unindexed-foreign-key` (the model-side partner of the `foreign-key-index` repository rule, and
  the counterpart of `nitpicker/no-unindexed-foreign-key`) reports a foreign-key column with no
  index that starts with it: only MySQL indexes a foreign-key column by itself. It reads SQLAlchemy
  `mapped_column`/`Column` with a `ForeignKey`, SQLModel `Field(foreign_key=...)` (also through
  `sa_column`), core `Table(...)` columns and `ForeignKeyConstraint` in `__table_args__`. A column is
  covered by `index=True` or `unique=True`, by being the first primary-key column, or by an `Index`,
  `UniqueConstraint` or `PrimaryKeyConstraint` (in `__table_args__`, in the `Table`, or a
  module-level `Index("ix", Model.column)`, also with `.desc()`) whose first column is it; a
  partial index (`postgresql_where`) does not count. `__table_args__` may be a literal, a sum of
  tuples or a `declared_attr` function. Columns of a mixin or abstract base defined in the same
  module are judged with the class that inherits them. Django indexes foreign keys itself, so only a `ForeignKey`
  with `db_index=False` is reported, unless `Meta.indexes`, `unique_together`, `index_together` or a
  `UniqueConstraint` lists the field (or `<field>_id`) first; a conditional index does not count,
  and `db_constraint=False` passes. A project whose manifests name only MySQL or MariaDB drivers, or
  whose settings use `django.db.backends.mysql` without PostgreSQL, is left alone. SQLAlchemy
  models are left to the migrations when the project has an Alembic `versions/` folder with a
  revision (`down_revision = ...`) next to an `env.py`; `foreign-key-index` then checks the
  revisions. Manifests are read from the project root and `requirements/`. Tests are skipped.
- `unversioned-orm-entity` (Java and Kotlin: `JpaVersion`; TypeScript: `nitpicker/no-unversioned-orm-entity`)
  reports a SQLAlchemy model that the project loads, changes and saves again without a `version_id_col`
  in its `__mapper_args__` (on the class or a base class): two requests that update the same row both
  succeed and the later one silently overwrites the earlier one. The row is loaded by `session.get`,
  `session.scalars(select(Model))`, `session.execute(select(Model))` or `session.query(Model)` (a single
  row through `first()`, `one()` or `scalar_one()`, or each row of a loop), assigned an attribute, and the
  function then commits, flushes, or calls `add` or `merge`. Django has no built-in version column, so
  Django models are not reported, and neither are models that are only read or only inserted. Allowed:
  `version: Mapped[int] = mapped_column(default=1)` with `__mapper_args__ = {"version_id_col": version}`.
  An exception fits only when concurrent writers of the table are ruled out another way, such as
  `with_for_update()` or a single writer.
- `in-memory-update` reports rows loaded only to set model fields to the same value and write them back, where one update
  statement does it without loading anything. The rows are a query result as `in-memory-query` reads it
  (a Django queryset or `list()` of one, a SQLAlchemy `.all()` list, or `session.scalars(select(Model))`
  and `session.query(Model)` iterated directly). The loop body only assigns known model columns to values
  that do not read the row: constants, names and attribute reads (`settings.LIMIT`), never a call, because
  `secrets.token_hex()`, `uuid4()` or `now()` gives each row its own value; the rows are read nowhere else;
  and the write-back follows the loop: Django `Model.objects.bulk_update(rows, [...])`, SQLAlchemy
  `session.commit()` or `flush()` (also awaited) or `bulk_save_objects(rows)`. A body that reads the row,
  calls a function, assigns a property, or saves inside the loop is left alone (a per-row `save()` is
  `io-in-loop`'s, and so is a loop of per-row deletes: `row.delete()`, `session.delete(row)`, so this rule
  reports no delete shape). A model whose bulk statement would skip behavior is left alone: a `save()`
  override, a `validates` method, a `pre_save` or `post_save` receiver for it (or one without a sender), a
  SQLAlchemy `before_update`, `after_update`, `before_flush` or `after_flush` listener, an `auto_now` or
  `auto_now_add` field, `HistoricalRecords`, a `version`, `version_id`, `row_version` or `revision` column
  and `version_id_col`. Tests and migrations are skipped.
- `row-for-one-column` and `row-for-existence` report rows that a query loads whole when the database can
  return far less. A query result is read as `in-memory-update` reads it. `row-for-one-column` reports a
  comprehension (`list`, `set` or generator, one `for`, no `if`) whose element is one attribute of the row
  (`[u.email for u in User.objects.filter(team=team)]`, `[u.email for u in session.scalars(select(User))]`),
  over the query directly or a local that is assigned once and read once; the allowed form is
  `values_list("email", flat=True)` or `select(User.email)`. The attribute must be a column the project
  declares on the model: a relationship, a foreign key accessor, a property or a method is left alone, and
  so are queries that already narrow the columns (`only`, `values`, `values_list`, `load_only`,
  `with_entities`, a `select` of columns). `row-for-existence` reports a count or one row that is only
  tested: `.count()` compared with `> 0`, `>= 1`, `!= 0`, `== 0`, `< 1` or `<= 0` or used as a truth test,
  and `.first()` compared with `None` or used as a truth test, on `Model.objects` or a queryset, a
  SQLAlchemy `session.query(Model)`, `session.scalars(select(Model))` or `session.execute(select(Model))`;
  and `session.scalar(select(func.count()).select_from(Model)...)` or
  `session.execute(select(func.count(...))).scalar()` with the same comparisons. A `first()` kept in a
  local counts when the local is read once and that read is the test; a related manager
  (`team.user_set.count()`) and a model the project does not declare are left alone. The list emptiness
  forms (`len(rows)`, `if rows:`) are `in-memory-query`'s. Tests and migrations are skipped.
- `falsy-default` reports a parameter whose annotation can be falsy (`int`, `float`, `str`, `bytes`,
  `bool`, a list, dict, set or tuple type, a `Sequence`, `Mapping`, `Decimal`, `timedelta`) and is
  `None` by default or by its type, when the body writes `param or default` or
  `param if param else default` in a value position: an assignment, a return, an argument. A default
  that is itself empty (`or []`, `or {}`, `or ""`, `or 0`, `or ()`, `or set()`) is not reported,
  since the falsy value is already what it becomes. A parameter the function compares with `None`
  anywhere, a condition (`if a or b`, `while`, `assert`, `bool(...)`, `not`, an `and` chain, a
  comprehension filter), an unannotated parameter and a parameter of a class that is never falsy
  (`Path`, a project class) are not reported. The allowed form tests `None` only:
  `limit if limit is not None else DEFAULT_LIMIT`.
- `null-valued-input-key` reports, on a mapping that comes from external input, `m.get(key, default)` and
  `m.setdefault(key, default)` with a default that is not `None`, and `if "key" in m:` (also in a
  conditional expression or before an `and`) whose body then reads `m["key"]` without testing the value:
  a key sent with `null` is present, so the default never applies and the code gets `None`. The mapping
  is the result of `json.loads`/`json.load`, `response.json()`, `request.json()`/`get_json()`, `request.data`,
  `request.json`, a `model_dump()` that keeps nulls, a nested value read from one of those by a string key,
  a `cleaned_input` parameter, an `input` or `data` parameter and the `**kwargs` of a mutation or resolver method
  (`clean_input`, `perform_mutation`, `mutate`, `resolve_*`), or a parameter such as `payload` or `data`
  annotated `dict[str, Any]` or `Mapping[str, Any]`, and a local assigned only from those. Not reported:
  `m.get(key)` without a default, a `.get(key, default)` that is followed by `or`, compared with `==` or
  `is`, a `TypedDict` or pydantic model, a dict the code builds itself, `model_dump(exclude_none=True)`,
  a read that is itself tested for `None` or truth, and test files. The message names the allowed form:
  `m.get(key) or ""` only when the default is the empty value of the type, `v if (v := m.get(key)) is not None else default`
  where `0` or `False` is valid (the message never suggests `or` for a number default), and
  `m.get(key) is not None` instead of `key in m`.
- `missing-key-subscript` reports a `mapping[key]` read (not a write or `del`) where the mapping is a
  request mapping (`request.session`, `request.COOKIES`, `request.GET`, `request.POST`, `request.headers`,
  `request.query_params`, `request.cookies`, also through `self.request`, and `scope["cookies"]`), the
  result of `jwt.get_unverified_header(...)`, the result of `.json()` on a request (also
  after `await`) or, assigned to a name that contains `config`, `metadata`, `discovery`, `document`, `well_known`,
  `manifest`, `openid` or `oidc`, on a response, or the `data` attribute of `self.coordinator` (the refreshed data
  of a `DataUpdateCoordinator`), directly or through a local assigned only from one of these. A missing key
  raises `KeyError`: a 500 for an expired session, a failed update for a device that left the data. Not
  reported: a read of a key the same function tests with `key in mapping`, reads with `.get(key)` or
  `.pop(key)`, writes the function made earlier (`request.session[key] = value`), a read inside a `try`
  that catches `KeyError`, `LookupError` or `Exception`, a mapping the code builds itself, a typed
  model, and test files. The message names the allowed form: `.get(key)` with the missing case handled, a
  `key in mapping` guard or a `try` that catches `KeyError`.
  comprehension filter) and a parameter of a class that is never falsy (`Path`, a project class) are not reported. A
  `QuerySet` parameter counts as falsy (an empty, permission-filtered queryset is a valid value), and so does an
  unannotated parameter that defaults to `None` when the function replaces it with a queryset built from a model
  manager and queryset methods (`qs = qs or Attribute.objects.filter(owner=user)`); `.first()` and `.get()` are not
  querysets. A method of a project class derived from `QuerySet` or `Manager` (also behind `as_manager()` or
  `from_queryset`) counts when it has no annotation or a `QuerySet` annotation and every `return` is a chain on `self`
  (`self.filter(...)`, `self.get_queryset()...`); a method that returns a row (`self.get(...)`, `.create(...)`) does
  not. The allowed form tests `None` only: `limit if limit is not None else DEFAULT_LIMIT`,
  `qs if qs is not None else Row.objects.all()`.
- `presence-truthiness` (report-only: its findings print as design notes and never fail the change)
  reports an optional string or boolean (`Optional[str]`, `str | None`, `bool | None`, known from the
  annotation of a parameter or an annotated local) tested for truth as a presence check, where `''`
  or `False` reads as missing, and only when the project shows that falsy value is valid there (the
  finding names the evidence): the annotation is a `TypeVar` or a `Literal[...]` that contains `''` or
  `False`, or the name receives a literal `''`, `0` or `False` elsewhere in the project (a
  keyword or positional argument passed to that very function (the callee is matched by its simple
  name; an unresolved callee gives no evidence), a `**{...}` dict entry passed to it, or an
  assignment to an attribute of another object for a class field of that name), tests included. An initial assignment, a class field or a parameter default is
  the "not set yet" value and is not evidence. A
  value with no such evidence, such as a `str | None` read from a request, is not reported. Reported
  forms: `x if x else d` or `if x:` whose branch uses `x`, `x or d` on an
  annotated local (a parameter is `falsy-default`'s), `filter(None, items)` and
  `[v for v in items if v]` over a `list`, `Sequence`, `Iterable` or `set` of such a type. The
  allowed form tests `None` only (`x is not None`, `x if x is not None else d`). Not reported: a
  plain `str` or `bool`, `x or ''` and `x or False`, a test that does not use the value, a name the
  function binds again, and test files. When an empty string or `False` must take the same path as
  a missing value, add an exception for the rule.
  Item 3 of the same rule, a lookup in a mapping of numbers, is reported too: `usage.get("a") or usage.get("b") or 0`
  and `options.get("limit") or 10` on a parameter or annotated local typed `dict[str, int | float]` (also `Mapping`),
  where `0` is a stored value that the `or` replaces; an `if (v := table.get(k)):` or `v = table.get(k)` followed by
  `if v:` whose branch stores or returns `v` (an assignment or a `return`; a value only passed to a call is not); and
  an `or` chain of two or more `.get(key)` lookups on a name assigned once from `json.loads(...)`, `.json()` or
  `.model_dump()` that ends in a number or `None` (a text, list or dict fallback is not reported). An `or` chain in a
  condition (`if`, `while`, `assert`, `bool(...)`) is not reported. Not reported: `table.get(key) or 0`, a lookup with
  a default argument, a mapping of strings or an unannotated one, a rebound mapping, a test whose branch does not use
  the value, and a single lookup of parsed data with a default. The allowed form tests `None` only:
  `value = table.get(key)`, then `value if value is not None else DEFAULT`.
- `http-value-case` reports HTTP text compared by exact case, in production code. A value read by
  `request.headers["x"]`, `request.headers.get("x")` (any mapping or attribute named `*headers`) or
  `request.content_type`, of a header whose value is case-insensitive (`Content-Type`, `Accept*`,
  `Content-Encoding`, `Transfer-Encoding`, `Connection`, `Upgrade`, `Cache-Control`, `Authorization`,
  `Host`, `Origin`, `Forwarded`, `X-Forwarded-Proto` and the like), a `urlparse(...).netloc`,
  directly or through a local assigned once, is reported when it meets a string literal with a
  letter in `==`, `!=`, `in`, `startswith`, `endswith`, `find`, a `match` statement, a
  `re.match`, `search` or `fullmatch` without `re.I`, or as the key of a table. Also reported:
  `name.startswith("__Host-")` or `"__Secure-"` without `lower()`, a file extension from
  `os.path.splitext(...)[1]`, `Path(...).suffix` or `split(".")[-1]` used as the key of a table named
  `mime` or `content_type` without `lower()`, and a capitalised header name read from a plain copy of
  the request headers (`dict(request.headers)["Content-Type"]`). Not reported: `.lower()`,
  `.casefold()` or a parser on the way (`email.message.Message.get_content_type`,
  `werkzeug.http.parse_options_header`), the request header mapping itself (it ignores case), an HTTP
  method (case-sensitive) and a parsed URL's `scheme` and `hostname`, which `urllib` lowercases.
  Allowed form: `value.lower()` or `casefold()` first, or a parser.
- `hand-split-http-header` reports a structured header (`Accept*`, `Content-Type`, `Cache-Control`,
  `If-None-Match`, `If-Match`, `Cookie`, `Forwarded`, `Content-Disposition`) split by hand: `split`,
  `rsplit` or `partition` on `,` or `;`, or a `re` call whose pattern has a separator, `q=`,
  `charset` or `boundary`. Allowed form: `email.message.Message`, `werkzeug.http`
  (`parse_options_header`, `parse_accept_header`, `parse_cache_control_header`, `parse_etags`) or
  `http.cookies.SimpleCookie`; a library that is itself the parser takes an exception.
- `pair-split-drops-rest` reports `text.split(":")[1]` and `text.split("=")[1]` (no limit), the first two parts of the
  split unpacked (`key, value = text.split(":")[:2]`), and a local assigned from such a split and then
  read as `parts[1]` with no `len(parts)` comparison against 2 and no slice from the second part on: the
  second part is cut at the next separator, so a URL, a message with several colons or base64 padding loses its
  tail. Allowed form: `text.partition(":")`, `text.split(":", 1)`, `key, value = text.split(":")` (it raises
  on a third part) or a length check. Not reported: other separators, constant receivers, clock names
  (`time`, `clock`, `duration`, `hhmm`, `ratio`, `aspect`), one part of coordinates split on `:`
  (`coordinates.split(":")[1]`, a `gav`) and test files.
- `delimited-lookup-key` reports a key of a dict or set (a name or attribute assigned `{}`, `dict()`, `defaultdict(...)`,
  `set()` or similar in the module, or a parameter or annotation typed `dict`, `set`, `Mapping` and the like) built by
  joining two `str`-annotated names (parameters or annotated locals) with punctuation, as an f-string, `a + ":" + b` or
  `":".join([a, b])`, directly or through one local assigned once, and used in `d[key]`, `d.get`, `d.setdefault`,
  `d.pop`, `add`, `discard`, `remove` or `key in d`: `"a-b"` with `"c"` and `"a"` with `"b-c"` give the same key. Allowed form:
  a tuple key, a `NamedTuple` or a frozen dataclass. Not reported: parts that are not annotated `str`, id-like names (ending
  in `id`, `uuid`, `hash`, `index`, `count`), one string part with a constant, `.format` and `%` keys, environment and
  config mappings (not recognised as dicts) and test files.
- `host-port-colon-split` reports `split(":")`, `partition(":")`, `index(":")` and `find(":")` on a value named `host`,
  `hostname`, `authority`, `origin`, `netloc` or `*_host` (a name or an attribute), or on a read of the `Host` or
  `X-Forwarded-Host` header (`headers.get("Host")`, `headers["x-forwarded-host"]`): an IPv6 literal (`[::1]:3000`) has
  colons of its own, so the host becomes `[` and the port is lost. Allowed form: `urllib.parse.urlsplit("//" + host)`
  with `.hostname` and `.port`, or `ipaddress.ip_address`. Not reported: `rsplit`, other names (`address` and `addr`
  are left out, since MAC and IPv6 addresses are split on colons on purpose), a function that mentions `[` or `]` in a
  string, `.hostname`, `.port`, `ipaddress` or `ipv6` or counts the colons (`host.count(":")`, `host.find(":") == host.rfind(":")`), and test files.
- `prefix-without-boundary` reports `x.startswith(base)` where the argument is named like a directory
  (`dir`, `root`, `base`, `home`, `tmpdir`; not `path`, which is often plain text) or is built from a
  path-shaped text and does not end in a separator, a bare origin literal (`"http://localhost"`),
  `host.endswith(domain)` where the argument is a host name with no leading dot and the receiver is a host, URL or path.
  Not reported: an equality test of the same two values in the condition, a character check after the prefix
  (`x[len(base)] == "/"`), an argument that ends in a separator or is assigned one in the function, and `domain.startswith(".")` in the function.
  A text such as `"node_modules" in path` and a bracket test (`host.endswith("]")`) are left alone.
  Allowed form: `x == base or x.startswith(base + "/")`, `host == domain or host.endswith("." + domain)`.
- `unanchored-affix-replace` reports `x.replace(".git", "")` (a file suffix literal removed) and
  `x.replace(root_dir, "~")` where the pattern is a directory-named value, `os.getcwd()`, `Path.home()` or a
  part of a parsed URL. Not reported: a replace in the same condition as `startswith` or `endswith` of the
  pattern. Allowed form: `removesuffix`, `removeprefix`, or `urlsplit(...)._replace(...)`.
- `case-mismatched-lookup` reports `x.lower() in values`, `values.get(x.upper())` and `values[x.lower()]`
  where `values` is a literal collection with a member of another case, or a copy of a parameter, and a
  collection filled with `x.lower()` that is read with `x`. Allowed form: normalize both sides where the
  collection is built.
- `precondition-message-names-other-value` reports `if x is None: raise ValueError("name must ...")` and
  `assert x is not None, "name must ..."` where the message starts with the name of another parameter or local
  of the function, camel and snake case alike (`TimeUnit` for `time_unit`). Not reported: a message that also
  names the checked value or ends in the same word, a checked local derived from the named one (`stripped = title.strip()`),
  and a function whose own name is the first word (a setter). Allowed form: check the value the message names.
- `malformed-query-text` joins the literal parts of query text (`+`, `+=`, f-strings with the values opaque)
  and reports a comparison operator or `LIKE`/`IN`/`BETWEEN` with no operand, an `INSERT` whose literal column
  and value lists differ in length, and two parts that join into one word. Parts given as implicit adjacent
  literals are one string to the parser, so only the first two forms are seen there.
- `unpaged-listing` reports `client.list_objects_v2(Bucket=...)`, `list_objects` and `list_object_versions` with
  a `Bucket` argument, and `r.ft(index).search(query)`, read once in a function that never follows a marker
  (`ContinuationToken`, `NextContinuationToken`, `IsTruncated`, `Marker`, `get_paginator`, `paginate`, `paging`)
  and passes no `MaxKeys`. Allowed form: `get_paginator("list_objects_v2")`, a loop on the token, or
  `Query(...).paging(offset, count)`. A response only tested for presence (`["KeyCount"] > 0`,
  `"Contents" not in response`) is not reported.
- `self-recursion` reports a function or method that calls itself, and functions of one module (or
  methods of one class, called as `self.name(...)` or `cls.name(...)`) that call each other
  (`is_even` and `is_odd`), in production code. A function passed to `map`, `filter`, `sorted`, `min`,
  `max` or `reduce` counts as called; a call inside a nested function counts for that function, and a
  call to a nested function's enclosing function is reported on the enclosing function. A cycle is
  reported once, on the call of the function declared first. The allowed forms are a `for` loop over
  `range(attempts)` for a retry or poll, a loop over a worklist that each step extends with the
  node's children for a tree walk, and a comprehension or `itertools.chain.from_iterable` for flat data;
  a call on another object (`child.walk()`) and tests are not reported. A recursion that stops at a fixed depth is not reported either: every call of the
  cycle passes on one parameter that counts the calls (`depth + 1`), and no way around the cycle misses a
  comparison of it with a number, or a module constant (`if depth > MAX_DEPTH: return None`). The limit is at most 500 stack frames: 500 for one
  function, 250 for a cycle of two or for a call inside a comprehension or generator.
  Any other bounded, deliberate recursion takes an exception.
- `null-branch-fall-through` reports `if x is None:` (or `x == None:`, `None is x`, `self.field`)
  with no `else` whose body does something (a call, a write, an append, a log, an assignment of a
  placeholder to another variable) and does not leave (`return`, `raise`, `break`, `continue`,
  `sys.exit`, `exit`, `os._exit`, a call to a project function that never comes back, or an assignment to `x`), when later in the same block `x` is read
  as present: `x.attr`, `x.method()`, `x[i]`, `for item in x`, `len(x)` (also `list`, `tuple`,
  `set`, `sorted`, `sum`, `iter`, `enumerate`, `min`, `max`), unpacking, `*x`, or an argument of a
  call the branch also made with a placeholder (`out.append("null")` then `out.append(str(x))`). It is
  reported on the `if` line, and the message names the first later use (`x.foo()`, shortened to 40 characters), not its line. A branch that calls a function or method other than `print`, a logging call or a writer given
  literals does not count when `x` is `self.field` or a module variable, since that call may set
  it; `fail(...)`, `abort`, `die`, `panic` and a project function that never comes back count as leaving. Such a
  function is annotated `NoReturn` or `Never`, or raises on every path; a method that a subclass of the project replaces, or that raises `NotImplementedError`,
  and a decorated function do not count. It is found through imports, also `from texts import refuse` in a script beside
  `texts.py`, in a folder that is no package. `empty-sequence-access`, `null-branch-fall-through`, `self-recursion` and the rules that follow the
  end of a loop read calls this way. A
  `match x:` with a `case None` ends the search. A use inside `try` is still reported.
  Not reported: an empty branch (`pass`), `if not x:`, a use
  after another test of `x` (`if x is not None`, `x and x.attr`, `x if x else ...`, `assert x`,
  `isinstance`), a lambda or function that is not called on the spot, and test files.
- `uninjectable-delay` reports `time.sleep`, `asyncio.sleep`, `trio.sleep`, `anyio.sleep` or `gevent.sleep` (the
  delay as the first argument or `seconds`/`secs`/`delay`) whose delay is a module constant of 500 ms or
  more (a number, or a product or sum of numbers and such constants, assigned once), inside a public
  function or method (no name starting with an underscore) with no parameter that has a default or is named
  like `delay`, `interval`, `timeout`, `options` or `config`. A test of it waits the delay out. Allowed form:
  `def poll(delay=RETRY_DELAY)` with `time.sleep(delay)`, or an `__init__` that keeps the delay in a field.
  Not reported: a literal delay, a short delay, a private function, a nested function of a function, and
  test files. It is reported on the sleep call.
- `discarded-new-value` reports an expression statement that calls a method which returns a new value and changes
  nothing, so the call does nothing and the code goes on with the old value. The receiver must be known from the file:
  a string, bytes, tuple or set literal or constructor call, a `datetime`, `date`, `time` or `timedelta` (a
  constructor, `now()`, `utcnow()`, `today()`, `fromisoformat()`, `strptime()`, `django.utils.timezone.now()`), a
  `pathlib.Path`, or a Django manager or queryset (a chain that starts at `Model.objects`), through a parameter or
  local with that annotation or with only assignments of that kind, and through the results of the methods below.
  Reported methods: `str` and `bytes` methods (`strip`, `lower`, `replace`, `split`, `join`, `startswith` and the
  rest, but not `encode`, `decode` or `index`), `replace`, `astimezone`, `isoformat` and `strftime` on datetimes,
  `with_suffix`, `with_name`, `with_stem`, `joinpath` and `resolve` on paths, `union`, `intersection`, `difference`,
  `symmetric_difference` and `copy` on sets, and `filter`, `exclude`, `order_by`, `annotate`, `values`, `distinct`,
  `select_related`, `prefetch_related`, `using`, `all`, `none` and the other chain methods of a queryset. It also
  reports a truth test (`if`, `while`, `not`, `and`, `or`, `bool(...)`, `assert`) of `QuerySet.delete()`,
  `get_or_create()` or `update_or_create()`, which return a tuple that is always true. Not reported: a name with no
  known type, a name bound by a loop, `with`, an import or an unpacking, a project class with a method of the same
  name, a call inside a `try` body (an error probe such as `text.format()`), in-place methods (`set.update`,
  `list.sort`), an unpacked tuple, and test files. The allowed form is to assign or return the result. ruff `B018`
  covers only expressions that are not calls, so no ruff rule reports these.
- `nullable-dereference` reports, in a Django project, a value that can be `None` where the function
  uses it as present (an attribute, a call, a subscript, a `for` loop, a `len()`, `sorted()` or `list()`
  argument, an ordering comparison or an `in` test) with no check before the use in the same function.
  The value is a `null=True` field of a model (any field type, also `ForeignKey`, `OneToOneField` and
  `JSONField`) read through `self` in a method of the model or through a variable that holds one row (a
  `get()`, `first()`, `last()`, `earliest()` or `latest()` result, a loop variable over a model queryset, or
  a parameter annotated with the model); the result of `.first()` or `.last()` on a model queryset; a
  `.get(key)` without a default on `cleaned_data`, `validated_data`, `attrs`, `kwargs`, `request.GET`,
  `request.POST`, `request.data` or `request.session` (also through a variable and `a.get(x) or b.get(y)`);
  or an attribute of `request.user` that only a signed-in user has (a field, property or reverse accessor of
  the project's user model, or `email`, `first_name`, `last_name`, `get_full_name`). Quiet: an `is None` or
  `is not None` test, a truthiness test, `if not x: return`, `x and x.attr`, `x or default`, `x.attr if x
else ...`, `assert x`, `isinstance(x, ...)` before the use, an assignment to the same name or attribute
  before the use, a use inside `try` with an `except` that catches `AttributeError`, `TypeError` or
  `Exception`, a row from a queryset filtered with `field__isnull=False` or `field=...`, an instance made by
  `create()` or the model constructor, a many-to-many field, a view or class marked with `login_required`,
  `permission_required`, `LoginRequiredMixin`, `IsAuthenticated` or `permission_classes`, and test files.
  `request.user` is checked against `is_authenticated` and `is_anonymous`. One finding per value and
  function, on its first unguarded use. Allowed form: check the value first, use `value or default` or
  `getattr(value, "attr", None)`, or narrow the queryset; add `django-stubs` or `django-types` so the
  type checker sees these values as Optional.
- `django-types-missing` reports once per run, on the first model class of the project (by path), when
  Django is a dependency (`pyproject.toml`, `Pipfile`, `setup.cfg`, `setup.py`, `requirements*.txt` or
  `requirements/*.txt`) and none of those files, `mypy.ini`, `tox.ini` or `pyrightconfig.json` mentions
  `django-stubs`, `django-types` or `mypy_django_plugin`. Python has no setup-notice channel for this, so
  it is a script rule. A project without Django models or without Django in its dependencies is not
  reported. The project installs and configures the plugin; nitpicker changes no type checker config.
- `non-unique-lookup` reports, in a Django project, `get`, `aget`, `get_or_create`, `aget_or_create`,
  `update_or_create` and `aupdate_or_create` on `Model.objects`, `Model._default_manager`, `cls.objects` or a
  queryset built from them (`filter`, `exclude`, `order_by`, `select_related` and the other chain methods,
  also through a variable) in three cases. The lookup keywords (outside `defaults`, and with the
  `filter(...)` keywords before the call) do not cover the primary key, a `unique=True` field, a
  `OneToOneField` or every field of a `unique_together` or `UniqueConstraint` (a constraint with a
  `condition` counts when the lookup names its fields; `fk_id`, `fk__pk` and `pk` count as the field);
  `get` or `aget` is given an `|` of `Q` objects; or `get_or_create` or `update_or_create` has a
  `JSONField`, `ArrayField` or `TextField` in its lookup keywords. One finding per call, naming the
  keys. Quiet: a unique lookup, `filter(...).first()`, mutable fields in `defaults`, keyword expansion
  (`**lookup`), `~Q(...)` or any lookup name the model does not declare (an annotation), a model with a
  base class or a `Meta` constraint the rule cannot read (a base from another package, a constraint built
  from expressions) and test files. A related manager (`site.group_set.get(...)`, a reverse accessor) is
  checked when the owner is `self` in a model method, a parameter annotated with the model or a row from
  `get()`, `first()` or `last()`; for a reverse foreign key the parent field counts as part of the lookup,
  and an untyped owner is not reported. Allowed form: a unique
  lookup, or `filter(...).first()` when several rows are possible.
- `empty-filter-condition` reports a Django `Q` (`django.db.models.Q`) with no conditions that reaches the
  positional argument of `filter`, `exclude`, `get` or `aget`, where a filter without conditions selects
  every row and a later `delete()`, `update()` or add acts on the whole table. Reported forms: a literal
  `Q()`, `Q(...) if cond else Q()` (also `x or Q()`), `functools.reduce(or_, items, Q())`, a variable
  that holds one of these, and a variable that starts as `q = Q()` and is filled in a `for` or `while`
  loop (`q |= Q(pk=m)`) in the same function. The message names the argument. Quiet: `queryset.none()`
  for the empty case, `pk__in=ids`, a `Q` with conditions on every branch, a `reduce` that starts from a
  `Q` with conditions, a loop variable whose `Q` or whose iterable is tested before the query (`if not
ids: return`, `if not q:`), a `Q` that is not the Django one and test files. A lookup value that is only
  tested for emptiness elsewhere in the function is not reported. The same rule reports a SQLAlchemy
  `or_()` with no arguments, or one spread over a list that can be empty (`or_(*items)`, also
  over a comprehension) given to `where`, `filter`, `exclude` or `get`, unless `items` (or the comprehension's
  iterable) is tested earlier (an `if`, a walrus test, `len()`) or is a literal list with items. Only OR
  accumulation is reported (`|=`, `|`, `operator.or_`, `or_`): an empty AND (`q &= ...`,
  `reduce(and_, ...)`, `and_(*conds)`) means no restriction and stays quiet.
- `unresolved-query-field` reports, in a Django project, an entry of a setting that names a model field the
  model does not have. Checked: `search_fields`, `ordering_fields`, `ordering`, `filterset_fields` and
  `filter_fields` of a Django REST framework view (the model comes from `queryset = Model.objects...` or from
  the `Meta.model` of its `serializer_class`), `search_fields`, `ordering` and `list_filter` of a
  `ModelAdmin` registered with `@admin.register(Model)` or `admin.site.register(Model, Admin)`, and
  `Meta.fields` and the `field_name` of a django-filter `FilterSet` with `Meta.model`. Each entry is resolved
  through the model graph (`__` paths through foreign keys, many-to-many fields and reverse accessors, `pk`,
  the `^`, `=`, `@`, `$` search prefixes and a leading `-`). It is reported when a part of the path is no
  field of the model it reaches, and when a `search_fields` entry ends at a relation instead of a column.
  Quiet: lookups after a field (`name__icontains`, `created__year`), key paths into `JSONField`,
  `HStoreField` and `ArrayField`, `"__all__"`, `"?"`, a name given by `.annotate(...)`, `.alias(...)`,
  `.values(name=...)` or `.extra(select=...)` anywhere in the project, a name declared as a class attribute
  of the model (a manager, `TaggableManager`, `GenericRelation`) or of the filterset, a model with a base
  class outside the project, and test files. Allowed form: a field or a `__` path that ends at a text
  column, such as `["app__name", "app__slug"]`.
- `filter-model-mismatch` reports a django-filter `ModelChoiceFilter` or `ModelMultipleChoiceFilter` in a
  `FilterSet` with `Meta.model` whose `queryset` is the manager chain of a model other than the target of
  the relation it filters (the `field_name`, or the filter name with and without the `_id` suffix, resolved
  on `Meta.model`), and one whose `to_field_name` is not a field of the queryset's model. A queryset of a
  subclass or a parent of the target, a filter that names no relation of the model, a `to_field_name` of
  `pk` and a queryset that is not a model manager chain are not reported. Allowed form: the queryset of the
  relation's target model, and a `to_field_name` that is one of its fields.
- `serializer-null-mismatch` reports, in a Django REST framework serializer, a declared field whose null or
  required setting disagrees with the model or the method behind it. In a serializer with a resolvable
  `Meta.model`, a declared field (a serializer field, a related field or a nested serializer, with its
  `source` or its own name resolved through the model graph, also through `a.b` paths) over a `null=True`
  column or a reverse one-to-one relation that may be missing, without `allow_null=True`, is reported as
  `null`; a field with no `required`, `default` or `read_only` setting over a model field with `blank=True`
  or a default is reported as `required` (an explicit `required=True` is taken as intended). A
  `SerializerMethodField` whose method has a `return None` or a bare `return` without an `Optional` return
  annotation, or whose `extend_schema_field(...)` decorator does not say `allow_null` or `nullable`, is
  reported as `method`. Quiet: `many=True` fields, many-to-many fields, a `source` that is no model field
  (a property, a method), a field with `allow_null=True` or a non-constant `allow_null`, the automatic fields
  of `Meta.fields` with `extra_kwargs`, a method that never returns `None`, and test files. A `Meta.fields`
  list that leaves out fields the sibling serializers expose, and a writable relation that should be
  `read_only`, are not checked. Allowed form: `allow_null=True`, `required=False`, an `Optional` return
  annotation or `@extend_schema_field(...)` with `allow_null=True`.
- `serializer-fields-omitted` reports a `ModelSerializer` with an explicit `Meta.fields` list that leaves out
  a model field which at least 80% of the other serializers of the same model expose, when at least three
  other serializers of the model exist. The other serializers count with an explicit list, `"__all__"` or
  declared field names; a primary key is not reported. Quiet: serializers with `exclude`, and serializers
  whose class name or path contains `Nested`, `Brief`, `Minimal`, `Summary`, `List`, `Write`, `Create`,
  `Update` or `Input`, which are neither reported nor counted as peers, and test files. One finding per
  omitted field, on the `fields` list. Allowed form: add the field, or name the serializer as a variant.
- `unsortable-table-column` reports, in a `django_tables2.Table` with `Meta.model`, a declared column
  (`tables.Column`, `BooleanColumn`, `TemplateColumn`, `DateTimeColumn` and the other `django_tables2` column
  classes) that sorts by an accessor that is not a database field of the model. The accessor is the column
  name, or the `accessor=` string (`"a.b"` or `"a__b"`, also inside `A(...)`), resolved through the model
  graph. Reported: a name that is a property, a `GenericForeignKey`, or an attribute missing on a model
  whose bases are all in the project; a path that goes through a relation to a name the related model does
  not have; and an accessor that ends at a many-valued relation (a many-to-many field or a reverse
  accessor). Quiet: a column with `orderable=False` (or any `orderable` that is not `True`), with
  `order_by=`, with an `order_<name>` method on the table, a table with `orderable = False` in its `Meta`,
  `CheckBoxColumn`, `ActionsColumn` and `ManyToManyColumn`, project column classes, a name given by
  `.annotate(...)`, `.alias(...)`, `.values(name=...)` or `.extra(select=...)` anywhere in the project, a
  class attribute of the model that is not a field (a manager, a tag manager), a model with a base class
  outside the project, and test files. Allowed form: `orderable=False`, `order_by=` with real field names or
  an `order_<name>` method.
- `unreturned-result` reports an expression statement (also `await call()`) whose call resolves to a function that
  returns the type the enclosing function returns, so the result is dropped where it should be returned. The enclosing
  type is its return annotation, or, without one, the type of its other `return <call>` statements. The callee is a
  function of the same file or one imported from the project, a method found through `self` or `cls` in the class or
  its project bases, or `module.function`; its return annotation must be a class type, not a builtin (`int`, `str`,
  `bool`, `list[...]`, `None`, `Any`, `Self`). A union with `None` is compared without `None`, and a callee whose type
  is part of the enclosing union counts. When a `self.method()` call has no definition in the project because a base
  class comes from a library, the type is the one that the project's annotated functions return from that same
  `self.method()` call, when they all agree. Only a call that ends its block is reported: the last statement of the
  function body, the last statement of an `if`, `elif` or `else` branch (outside a loop) of a function that goes on to
  return something else, or the last statement of a branch that reaches a bare `return`. A call in the middle of a
  block, or at the top level of the body before a return, is a warm-up and stays quiet. Not reported: a call whose
  type differs, a callee that returns `self`, returns one of its own parameters or is decorated (other than
  `staticmethod`, `classmethod`, `abstractmethod`, `override`), a call with an argument that the function returns, a
  call on any other object, a generator, a function with no non-builtin return type, and test files. A subtype of the
  enclosing type is not recognized. The message names `return helper(...)`. ruff `RET` and `B018` do not cover a
  dropped call result.
- `unformatted-message-placeholder` reports a string that is not an f-string, has `{expr}` and is the message of an
  exception built with one argument (a builtin exception, a project exception without its own `__init__` or `__str__`,
  or a library class named `...Error`, `...Exception` or `...Warning`), of a logging call with one argument, of
  `warnings.warn`, or of `assert`. Every name of `expr` must be bound in the function or the module (`{url.path}`,
  `{str(exc)}`, `{LIMIT:>4}`), and at least one must not be a builtin. Not reported: an f-string, a literal with
  `.format` or `%`, an unbound name, `{{` escapes, `{}` and `{0}`, a docstring or a template kept in a variable, a
  call with a second argument (brace-style logging), a keyword argument that names the placeholder
  (`logger.info("User {user}", user=user)`) or `**kwargs`, and test files. ruff `RUF027` covers the same shape but is
  a preview rule, so it cannot be selected next to the stable rules; the `G` and `PLE120x` rules cover logging calls
  only.
- `exception-format-arguments` reports an exception built like a logger call: its first argument is a string literal
  with `%s`, `%d`, `%r` (and the other printf codes) or `{}`, `{0}`, `{name}`, and it gets more positional arguments
  (`raise ValueError("path %s not found", path)`). The exception stores a tuple and prints
  `('path %s not found', '/x')`. The classes are the same as above. Not reported: formatted text, a second argument
  with no placeholder in the text, a project exception that defines `__init__` or `__str__` itself or in a project
  base, the `SyntaxError` and `UnicodeError` classes with a details tuple, Django `ValidationError` and
  `PydanticCustomError` (they format later), `*args` and test files. The allowed form is an f-string, `%` or `.format`
  on the text.
- `gettext-format-mismatch` reports a `.format(...)` or `.format_map({...})` applied to a gettext call with a literal
  text (`_`, `gettext`, `gettext_lazy`, `pgettext`, `ngettext`, `npgettext` and the `ugettext` forms, from
  `django.utils.translation`, `gettext`, `flask_babel` or `babel`, or the bare names) whose placeholders do not fit
  the arguments: a named placeholder with no keyword of that name (a `KeyError` at run time), a positional placeholder
  with too few positional arguments (`IndexError`), a positional argument for a named placeholder, and a keyword or
  positional argument that fills nothing. For `format_map` the dict literal must have constant keys, and only missing
  keys are reported. The plural functions check every literal text against the same arguments. It also reports
  `format_map` inside the gettext call (`_("...".format_map(...))`), which formats before the lookup so the text is
  never found in the catalog. Not reported: `*args` or `**kwargs` in the call, a text that is not a literal, a dict
  that is not a literal, and test files. ruff `INT001`, `INT002` and `INT003` (selected in the Python preset) cover an
  f-string, `.format(...)` and `%` inside the gettext call; ruff `F522` to `F524` skip a literal wrapped in `_()`,
  which this rule checks.
- `number-truthiness` reports a number (`int`, `float`, `complex`, `Decimal`, `Fraction`, also
  `Optional` and `|` members) that is tested for truth, where `0` reads as false or missing: a
  parameter or annotated local, and a number field of a class in the same module read through a
  parameter of that class or through `self` (`message.retry`, `self.size`). Reported forms:
  `if count:`, `if not record_id:`, `x if retry else y`, `while left:`, `assert total`, a
  comprehension filter, an operand of `and`/`or` in a condition, any operand of `and` but the
  last, and an operand of `or` but the last, such as `limit or 10` on a required parameter (an
  optional one is `falsy-default`'s). Test files are checked too. Not reported: `bool(count)`, the
  last operand of an `and`/`or` outside a condition, an `or` that ends in `0` (`count or 0`), a name
  the function binds again (`count = len(rows)`, a loop target, an import, a nested `def`, an
  `except ... as` or a `match` capture; `count -= 1` and `count = count - 1` keep it a number), a
  name of a nested function, and a value whose type is not known. The sources are wider than the annotated names: a
  number field of a project class read through a parameter annotated with that class, including one imported from
  another module (the annotation must resolve to the project class through its import; a library class of the same
  name does not count), the result of a call whose project function has a number return annotation
  (`if (state := running_state()):`, a local assigned once from it, or the call tested directly; a method call counts
  only when its receiver is `self` or `cls` in the defining class or a name annotated with that class), a `timedelta`,
  and a `QuerySet` (a parameter, annotated local, or a local assigned once from a model manager chain made only of
  queryset methods such as `Row.objects.filter(...)`, `.exclude()`, `.order_by()`, `.values()`, `.annotate()` or
  `.select_related()`; `.get()`, `.create_user()`, `.get_current()` and a non-Django `self.objects.keys()` are not
  querysets). The allowed form compares: `count > 0`, `count != 0`, `index != -1`, `count is not None` for an optional
  value, `qs.exists()` for a queryset and `len(items) > 0` when emptiness is meant. Typed library stubs are not read,
  so a call to a library function that returns a number is not a source. This is the counterpart of the TypeScript
  preset's
  `nitpicker/strict-boolean-expressions`.
- `empty-sequence-access` reports `min(xs)` or `max(xs)` with one argument and no `default=`, and `xs[0]` or `xs[-1]`,
  when `xs` can be empty at run time: a name assigned once from a comprehension or generator with an `if`, from
  `filter(...)`, from `list(...)`, `sorted(...)` or `tuple(...)` of such a value or of a queryset chain
  (`list(Post.objects.filter(...))`), or from a call to the one project function of that name that is annotated to
  return a `list` or `Sequence` and queries the database (a queryset chain, `.all()` or `.fetchall()`; a method call
  counts only when the receiver is `self`/`cls` in the defining class or is annotated with it); the same expressions
  written directly in the call or subscript; and a parameter annotated `list`, `List`, `Sequence` or `MutableSequence`
  that the function itself tests for emptiness somewhere (a parameter nothing tests is assumed non-empty by contract).
  An empty sequence raises `ValueError` or `IndexError`. Not reported: a call with `default=` or with more than one
  argument, other indexes and slices, a tuple or unannotated parameter, a comprehension without a filter, a sequence
  that is rebound or grows (`append`, `extend`, `insert`, `+=`) in the function, a function not annotated as returning
  a list, test files, and any access that a guard dominates: an enclosing `if`, conditional expression, `while`,
  `and`/`or` operand, loop or comprehension over the sequence whose test or source names it, an earlier `if` that
  names it and returns, raises, continues, breaks, calls a project function that never comes back or reassigns it,
  the same tests of a name that is `None` for an empty sequence (`last = xs[-1].name if xs else None`, when nothing is
  taken out of the sequence), an earlier `assert` that names it, a local holding
  `len(xs)` that such a test names, a `match` on it, an earlier early-exit `if` whose test holds a comprehension over
  the same source as an inline generator, or a `try` that catches `ValueError`, `IndexError`, `LookupError` or
  `Exception`. The guard check is lexical, so a sequence known to be non-empty by construction takes an exception. The
  allowed form handles the empty case: `max(items, default=None)`, `if items:`, `len(items) > 0`,
  `next(iter(items), None)` or `qs.first()`.
- `timedelta-seconds-as-total` reports `.seconds` and `.microseconds` read on a `timedelta`, which are only the
  seconds (0 to 86399) and microseconds components: the days of a long difference are in `.days`, so a connection open
  for two days and one second reads as 1 second. The value is a `timedelta` when it is a difference of two values of
  which one is known to be a `datetime` or `date` (an annotated parameter or local, a call such as `datetime.now()`,
  `datetime.utcnow()`, `date.today()`, `datetime.fromisoformat()` or Django's `timezone.now()`, or a name assigned
  once from such a call), a `timedelta(...)` call (a literal of constants under one day is not reported), a name
  annotated `timedelta` or assigned once from such a value, or a `timedelta` field of the enclosing class read through
  `self`. Not reported: `total_seconds()`, a value whose `.days` is read anywhere in the same function, a name the
  function binds again, an unknown value, a project function that returns a `timedelta`, and test files. The allowed
  form is `(now - start).total_seconds()`, or `delta.days * 86400 + delta.seconds` written out when the components are
  meant.
- `parenthesised-tuple-argument` reports a parenthesised value that is not a tuple where a tuple of arguments is
  expected: `(x)` is just `x`, so a task or thread receives the bare value, a string is unpacked character by
  character, an id is not iterable and a pickle round trip breaks. It reads the source text, since the syntax tree
  drops redundant parentheses. The slots are a keyword argument named `args` or `parameters` (`params` and `vars`
  accept dicts and strings, so they are skipped), the second positional argument of `execute`, `executemany` or
  `run_sql` and of `apply_async`, the fourth positional argument of `Thread` and `Process`, and the second item of a
  tuple returned from `__reduce__` or `__reduce_ex__`. Not reported: `(x,)`, a tuple, a list, a dict, a set, a
  generator, `None`, a name or attribute that is plural (`values`, `params`, `ids`) or known to hold a sequence (a
  tuple or list display or a `fetchone()` or tuple-returning call assigned once, an annotation such as `tuple[...]`,
  `list[...]` or `Sequence[...]`), a call to `tuple`, `list`, `sorted`, `zip`, `split` or `fetchall` or to a plural
  name, a conditional expression, a subscript, an addition that is not a text operation, the `args` keyword of
  `subprocess.run`, `Popen` and the other subprocess functions and `parse_args`, and test files. The allowed forms are
  `(x,)`, a list `[x]` and a name that holds a tuple.
- `message-tuple-argument` reports a tuple used as the message of a logging call (`logger.info`, `log`, and the other
  level methods of a logger) or as the first argument of an exception class (a name ending in `Error`, `Exception` or
  `Warning`), directly or through a name assigned once. The tuple is a tuple whose first item is a text with
  `%s`-style or `{}` placeholders, or a one-item tuple of text (a stray trailing comma). The logger prints the tuple
  itself and never fills the placeholders. Not reported: separate arguments, a tuple without a placeholder text, and a
  tuple passed to any other call. The allowed form passes the format and its values as separate arguments
  (`logger.info("Processing %s for %s", item, user)`), or formats first for an exception.
- `untrimmed-request-text` reports request text that reaches a lookup without `strip()`, in a route
  handler (a decorated FastAPI or Flask function) or a function taking `request` (a Django view) of a module
  that imports a web framework. The text is a `str` (or `str | None`, `Optional[str]`) route parameter that
  is not a path parameter, header, cookie or dependency; a field typed `str` of a project class used as a
  parameter (a pydantic request model, `payload.name`); or a value read from `request.args`, `request.form`,
  `request.values`, `request.json`, `request.GET` or `request.POST` (`get` or subscript, directly or through
  a variable assigned once). It reaches a lookup when it is a keyword of a `filter`, `filter_by`, `get` or
  `where` method call (not an identifier such as `id` or `status`), an operand of `==`, `like`, `ilike` or
  `contains` inside one, an argument of a `find_...`, `search...` or `get_..._by_...` call, or a parameter of
  an `execute` or `fetch` call after its SQL. A name the function binds again (`name = name.strip()`), a
  model field typed `Annotated[str, StringConstraints(strip_whitespace=True)]`, a model whose class or a base
  class of the project sets `str_strip_whitespace=True` (`model_config = ConfigDict(...)` or an inner
  `Config` with `anystr_strip_whitespace`), and text that reaches no lookup are not reported. Django forms
  and DRF serializer `CharField` strip by default, so they are not read. The allowed form is
  `name = name.strip()` before the lookup, or one shared base model with
  `ConfigDict(str_strip_whitespace=True)` that the request models extend.
- `simpler-boolean-logic` and ruff's `SIM` rules report boolean logic with a strictly simpler
  exact form (#905; the counterpart of the TypeScript `nitpicker/simpler-boolean-logic` and of the
  Java PMD rules `SimplifyBooleanReturns`, `SimplifiedTernary`, `CollapsibleIfStatements`,
  `LogicInversion`, `ConfusingTernary` and `NegatedOperands`). Ruff covers `if c: return True`
  then `return False` (`SIM103`), a nested `if` (`SIM102`), `not a == b` and `not a != b`
  (`SIM201`, `SIM202`), `not not x` (`SIM208`), `True if c else False` and `False if c else True`
  (`SIM210`, `SIM211`) and `b if not a else a` (`SIM212`). The script rule adds the three forms
  ruff has no rule for, and prints the simpler form: `if not ready:` with an `else:` is
  `if ready:` with the branches swapped, `a if not ready else b` is `b if ready else a`, and an
  `and`/`or` whose every operand is a `not` is one negation (`not a and not b` is
  `not (a or b)`). Not reported: an `elif` chain (an `else:` that holds an `if` is swapped), an
  `if not` without an `else`, a test that is `not not x` (`SIM208`'s), a ternary with a ternary
  in either branch, the twisted ternary `SIM212` reports, a chain with an operand that is not
  negated, and a chain whose operand is itself such a chain (the inner one is reported first).
- `parameter-mutation` reports a parameter annotated as a `list`, `dict`, `set`, `deque`,
  `bytearray`, `defaultdict`, `OrderedDict`, `Counter`, `MutableSequence`, `MutableMapping` or
  `MutableSet`, or a project `TypedDict` (a class that derives from `TypedDict`, resolved
  through imports, subclasses, generic forms (`Box[int]`) and `Union` members, and treated as a
  `dict`; the functional `TypedDict("Name", {...})` form is not resolved), also `Optional` and
  `|` members, `typing` aliases and strings, that
  the function changes in place: `.append`, `.extend`, `.insert`, `.remove`, `.pop`, `.clear`, `.sort`, `.reverse`,
  `.update`, `.setdefault`, `.popitem`, `.add`, `.discard` and the other mutating methods of its type,
  an item or slice assignment (`p[k] = v`, `p[:] = x`, `p[k][j] = v`), `del p[k]`, an in-place operator
  that the type implements as mutation (`p += [x]` on a list, `p |= other` on a set or dict) and
  `random.shuffle`, `heapq.heappush`, `heapq.heappop`, `heapq.heapify`, `heapq.heapreplace`,
  `heapq.heappushpop` and `bisect.insort*` on it, a call on a nested item (`table[k].append(x)`),
  every target of `del a[0], b[k]` and of a tuple assignment, and the same operations on a one-hop
  alias (`alias = items`, `self.items = items`). A rebind makes the parameter a copy only when the
  right side is one (`list(p)`, `[*p]`, `{**p}`, `p.copy()`, `sorted(p)`, `p[:]`, `p + [x]`,
  `copy.copy`, `copy.deepcopy`, a comprehension, a class call that unpacks the parameter
  itself, such as `Movie(**p)`) and it comes before the first change; `p = p or []`
  and `if p is None: p = []` keep the caller's list on the other branch and are reported. A
  comprehension variable or lambda parameter named like the parameter is its own scope. Not
  reported: `self` and `cls`, unannotated and read-only (`Sequence`, `Mapping`) parameters,
  queues (`queue.Queue`, `asyncio.Queue`, which are not list-like types here), `pytest_*` hooks,
  `@override` and `@overload`, private helpers (`_name`) and functions nested in another function
  (the hazard is a public function that changes the caller's data), and test files. Attribute
  writes are not reported: a project `@dataclass` must be `frozen=True` (`frozen-dataclass`), so
  `p.field = v` raises at runtime and the type checker rejects it, and other class instances (a pydantic model, an
  ORM entity) are skipped like class instances in the TypeScript preset. A constructor
  that changes its argument is reported like any other function. The allowed form returns a new
  value (`[*items, item]`, `{**table, key: value}`) or copies the argument first.
- `unescaped-html-value` reports a value formatted into a string that holds an HTML tag (`<div`, `</a>`):
  an f-string placeholder, `+`, `%` or `.format(...)` with a value that is not escaped. Not reported: a
  constant, a number (`int(x)`, `len(x)`, a `%d` or `:.2f` spec), the result of a call with `escape`, `encode`,
  `sanitize`, `html` or `quote` in its name (`html.escape`, `markupsafe.escape`), a name or attribute that says
  it is markup (`html`, `safe`, `escaped`, `class`), a `<word>` after a `--flag` in usage text, a name annotated `int`, `float` or `bool` or a `range`
  index, a local whose every assignment is escaped or markup, the text of a `raise` or a logging call, and test
  files. A `+` chain is read like the f-string. Allowed form: `f"<td>{html.escape(name)}</td>"`, or a
  template engine that escapes.
- `expanding-replacement` reports `re.sub(pattern, repl, text)` and `re.subn`, and `.sub(repl, text)` on a name
  bound to `re.compile(...)` in the same file, when `repl` is a string built at run time: an f-string with a
  placeholder, `+` or `%` with a string, `str(x)`, `"..." .format(...)`, a string method (`strip`, `join`,
  `lower`), a parameter annotated `str`, or a local assigned from one of those. The template reads `\1`,
  `\g<name>` and backslash escapes, so a backslash in the value is expanded. Not reported: a constant, a
  lambda or function, a value with `.replace("\\", ...)`, a template whose constant part holds a backslash
  (the group reference is meant), a value of unknown type, and test files. Allowed form:
  `re.sub(pattern, lambda _: value, text)`.
- `pattern-translation` reports a chain of two or more `.replace(...)` or `re.sub(...)` calls on one value
  whose replacements are regex wildcards (`.*`, `[^/]*`, `.`) when the result reaches `re.compile`, `re.match`,
  `re.search`, `re.fullmatch`, `re.findall`, `re.sub` or `re.split` as the pattern (directly, through an
  f-string, `+`, or a variable used that way), and a chain whose replacements are `%` and `_` (a `LIKE`
  pattern), when no step escapes first: a root that is a call with `escape` or `quote` in its name
  (`re.escape(glob)`), or a replacement with a backslash-prefixed `%` or `_`, `\g<0>` or a group reference.
  Not reported: a single `replace`, constant text, a chain that does not reach a regex, and test files.
  Allowed form: `re.escape(value)` first and the wildcards restored from their escaped form, a
  tokenised pattern, or `fnmatch.translate`.
- `mutating-method-in-domain` reports, in a file under a `domain` directory (not tests; the scope of
  `any-in-domain` and `io-in-domain`), a function that calls `.append`, `.extend`, `.insert`, `.pop`,
  `.remove`, `.sort`, `.update`, `.setdefault`, `.add`, `.discard`, `.clear` or another mutator of its type on a
  parameter it did not create. A parameter annotated as a container (the types of `parameter-mutation`) takes
  every mutator of its type; an unannotated parameter takes only `.append`, `.appendleft`, `.extend`,
  `.extendleft`, `.insert`, `.sort`, `.setdefault`, `.discard` and `.popitem`, since `.add`, `.pop` or `.update`
  can belong to any object. Unlike `parameter-mutation`, it also covers private helpers, nested functions and
  `pytest_*` hooks; a call that `parameter-mutation` already reports is reported once, by that rule. Not
  reported: a list, dict or set created and filled in the same function, a parameter rebound before the first
  call (`items = list(items)`), `self` and `cls`, and a one-hop alias. There is no automatic fix. The message
  names the building forms: a comprehension, an unpacking (`[*items, item]`, `{**table, key: value}`),
  `sorted(items)`, or a copy first.
- `parameter-mutation` also follows a parameter, annotated or not, into what it holds. In a public function it reports
  a change to an object that the function reached through an item read of a parameter (`message.content[0].append(x)`,
  `table["a"]["b"].pop(k)`), through a local that was bound to an attribute or item read (`merged = first.content`,
  then `merged.append(x)`), through a loop or comprehension variable over a parameter's attribute, item, `.values()`
  or `.items()` (`for block in message.content: block.pop("index")`), and through a container the function filled with
  a parameter (`payload[k] = p`, then `payload[k].update(...)`). Over a bare parameter, a loop variable counts only
  when the annotation names a collection of collections (`list[dict[str, int]]`). The changes are `.append`,
  `.extend`, `.insert`, `.setdefault`, `.popitem`, `.pop`, `.sort`, `.reverse`, `.update(other)` and an item
  assignment or `del`. A shallow copy (`dict(p)`, `p.copy()`, `{**p}`, `p[:]`, `list(p)`) protects one level only, so
  `copy["nested"]["k"] = v` and `copy["nested"].append(x)` are reported while `copy["k"] = v` is not. `copy.deepcopy`,
  a rebinding to a new value (`block = {k: v for ...}`), a comprehension, a fresh local and read-only annotations
  (`Sequence`, `Mapping`, `str`, `tuple`) stop the walk. A change made straight on an attribute of a parameter
  (`owner.tags.append(x)`, `owner.background.update(items)`), the way an object argument is filled, `add`, `remove`,
  `clear` and keyword `update(...)` (they are also methods of ORM managers and querysets) are not reported, to keep
  the rule quiet where the receiver is not known to be a collection. A parameter changed directly is reported once, as
  before. Expect some noise on functions that exist to fill an argument object; copy first or exclude the path.
- `shared-state-mutation` reports shared mutable values that the code changes through a second holder. A module-level
  `dict`, `list` or `set` (a literal, a comprehension, `dict()`, `defaultdict(...)`, `deque(...)`; bound once, in this
  file or imported from a project module) that is passed to a project class constructor, positionally or by keyword,
  or stored in `self.x`, is reported at that line when the receiving class changes it: its `__init__` stores the
  parameter in `self.x` (or is a `@dataclass` field) and any method of the class calls a mutating method on `self.x`,
  assigns an item of it or applies an in-place operator, or `__init__` changes the parameter itself. A function
  decorated with `functools.cache` or `lru_cache` whose `return` is a list, dict or set (a literal, a comprehension,
  `list()`, `sorted()`, `dict()` or a local built from one) is reported at its definition when some caller in the
  project changes the result: `get()` then `.append`, an item assignment on it, or `result = get()` followed by such a
  change of `result` in the same function. The callee is the function of the same file, the one the call imports, or
  `self.name()` in the same file. A constructor is the class of the same file, the one the call imports, or the only
  project class of that name. Class attributes bound to a mutable literal and changed through `self` are
  `module-level-mutable-state`'s (it names them as `Class.attr in method`), and ruff `RUF012` stays off. Quiet: a
  tuple, `frozenset`, `MappingProxyType`, `copy.deepcopy(CONST)` or `dict(CONST)` handed over, a receiver that copies
  the parameter before keeping it, a class that never changes what it received, a cached function that returns an
  immutable value and callers that copy the result first. A constructor that cannot be matched to one project class by
  name, a value read through `django.conf.settings` and a callee in a class that the project does not define are not
  followed. Test files are skipped.

- `iterator-read-twice` reports a one-shot iterator that is read by two consuming operations on one path, once at the
  second read. The iterator is a name or `self.x` bound exactly once, in the function, to a generator expression,
  `map`, `filter`, `zip`, `iter`, `reversed`, `enumerate`, an `itertools` function (not `tee`) or a call to a
  generator function of the project (the same file, an import or `self.name()`). A consuming operation is a `for` loop
  or comprehension over it, `x in it`, `list`, `tuple`, `set`, `frozenset`, `sorted`, `sum`, `min`, `max`, `any`,
  `all`, `len`, `dict`, `enumerate`, `zip`, `map`, `filter`, `iter`, `reversed`, `Counter`, `deque`, `chain`,
  `reduce`, `.join`, `.extend`, `.update` or `.writelines` taking it, `*it`, tuple unpacking, `yield from it` and a
  call to a project function that iterates that parameter. One read inside a loop body (or a comprehension body) of a
  name bound outside it counts as repeated, unless the loop can `break` or `return`. A parameter annotated `Iterable`,
  `Iterator` or `Generator` (also `Optional` and `|` members) is reported when a consuming read is followed by another
  consuming read or by passing it to any call, and so is `update_fields` of a `save` or `asave` method (the parameter,
  or a name read from `kwargs.get("update_fields")` or `kwargs["update_fields"]`) when a consuming read is followed by
  a call that forwards the same name or `**kwargs`. Quiet: a single read, reads in the two arms of an `if` or `match`,
  a read in a branch that ends in `return`, `raise`, `continue` or `break` before the next one, a name bound more than
  once (`items = list(items)` materializes it), `itertools.tee`, reads in nested functions and lambdas, `Collection`
  and `Sequence` annotations, and test files. The local case is precise; the parameter case is a heuristic, since an
  `Iterable` argument is often a list.

- `parameter-not-forwarded` reports a parameter that is accepted and then not handed on, three ways. (1) A method that
  calls `super().<same name>(...)` and takes a parameter that the base method also declares (the base is found through
  the project's class hierarchy: the same file, an import, or, for a bare base name that is not imported, the only
  project class of that name; a base from an installed package is not followed, even when a project class has the same
  name), when the call does not mention it by position or keyword and the method reads it elsewhere (an unused
  parameter is ruff's `ARG002`). A call that expands `*args` or `**kwargs` of its own forwards nothing explicit, so it
  does not hide the parameter, unless the method put it into its own `kwargs` (`kwargs["retries"] = retries`,
  `kwargs.update(retries=retries)`); a call that expands any other `*x` or `**x` is skipped, and so is an override
  that does not name the parameter. (2) A function that calls a project function (same file, an import, or
  `self.name()`) with at least one of its own other parameters, when the callee has a keyword-capable parameter with a
  default and the same name as a parameter of the caller, the call neither names nor covers it by position, and the
  caller does not use it anywhere else (it accepts the flag and drops it). Only parameters count here, not locals,
  because a local that merely shares a name with a callee parameter is too common to report. (3) A class with
  `__init__` and `serialize()` that returns `(classpath, {...})` (the classpath is a dotted string, or the class
  derives from a `*Trigger` base, the Airflow trigger contract): every `__init__` parameter that is neither a key of
  the dict nor read as `self.<name>` or by name in a value is reported at the `return`. A dict with `**spread`, a
  class without both methods and test files are skipped. The allowed form passes the parameter, forwards
  `*args, **kwargs`, or removes the parameter from the override.
- `regex-unescaped-value` reports a function argument built into the pattern of a `re` or `regex`
  call (`compile`, `match`, `search`, `fullmatch`, `sub`, `subn`, `split`, `findall`, `finditer`,
  also imported by name or passed as `pattern=`) through an f-string, `+`, `%` or `str.format`,
  without `re.escape`: a `.`, `|` or `$` in the value changes the pattern. The value counts when it
  reads a parameter of the enclosing function or lambda (not `self` or `cls`), directly or through a local assigned from
  one, a `for` target or a comprehension over one. An `int`, `float`, `bool` or `complex` parameter,
  `re.escape` (also passed to `map` or used in a comprehension) or a helper whose name contains
  `escape` and `regex` or `pattern`, a `len()` or `int()` call, the condition of a conditional
  expression, a compiled pattern's `.pattern`, module constants and module-level code are not
  reported, and neither is a value passed as the whole
  pattern (`re.compile(pattern)`): the issue suggested reporting a non-constant whole pattern as a
  note, but a lone value is meant as a pattern far more often than not. The Java and Kotlin presets report the same mistake as
  `UnquotedRegexValue`, the TypeScript preset as `nitpicker/no-string-as-regex`. The plain-text form
  (`re.sub("abc", "", s)` for `s.replace("abc", "")`) is ruff's `RUF055`, still a preview rule in
  the pinned ruff, so it is not selected yet.
- `filter-unescaped-value` reports a function argument built into an LDAP search filter or a SCIM filter
  through an f-string, `+`, `%` or `str.format`, without escaping: a parenthesis, `*`, quote or backslash in
  the value changes which entries match or makes the filter invalid. LDAP: in a file that imports `ldap`,
  `ldap3` or `django_auth_ldap`, a string shaped like a filter (`(attr=...)`, `(&...`, `(|...`) that is the
  filter argument of `search`, `search_s`, `search_st`, `search_ext`, `search_ext_s` or `paged_search`, a
  `search_filter=`, `filterstr=` or `filter=` keyword, or the value assigned to a name such as `search_filter`
  or `filterstr`. SCIM: a string with an `attribute eq|ne|co|sw|ew|gt|ge|lt|le value` clause under a `"filter"`
  dictionary key, a `filter=` keyword or a name such as `scim_filter`. Only the value after the operator is
  checked (`=` in LDAP, the comparison operator in SCIM), never the attribute name, and only when it reads a
  parameter of the enclosing function (not `self` or `cls`), directly or through a local, and the parameter is
  not an `int`, `float`, `bool` or `complex`. A value wrapped in `escape_filter_chars` (`ldap3.utils.conv` or
  `ldap.filter`), a helper whose name contains `escape`, `quote` or `sanitize`, or `json.dumps`, a `.replace(...)` that
  escapes a quote, backslash, parenthesis or `*`, a parameter that the function rebinds to such a value
  (`username = escape_filter_chars(username)`; the assigned values are evaluated, not the raw parameter),
  `re.*` calls, a template
  passed to `ldap.filter.filter_format`, constants, module-level code and filter-shaped strings in files that
  do not use an LDAP library are not reported. Expect a few notes where a helper that is not named like an
  escape already cleans the value. The message names the escaping helper. It follows the same approach as
  `regex-unescaped-value`; the other presets have no counterpart yet.
- `regex-part-defect` reports a literal pattern of `re.compile`, `match`, `search`, `fullmatch`,
  `findall`, `finditer`, `split`, `sub` or `subn` with a part that never changes what it matches
  (`a|b|a`, `[_a-z_]`, an empty group), that does not do what it looks like (`a\bb`, which can never
  match), or that has a shorter form with the same meaning (`x{1}`, `(?:ab)c`). `regex-backtracking`
  reports one with nested or overlapping quantifiers that backtrack super-linearly (`^( *[a-z]+)*$`).
  Both run the checks of the TypeScript preset's `regexp/` rules on the pattern, with `re.I`,
  `re.M`, `re.S`, `re.A` or a leading `(?i)`, `(?m)` or `(?s)` read as flags, and the message names the
  part. A pattern outside the syntax Python and JavaScript share is skipped, never misreported:
  `(?P<name>...)`, `(?x)` and `re.VERBOSE`, `\A`, `\Z`, a `$` before the end (Python's `$` also
  matches before a final newline), `\p`, a character above ASCII, `\w`, `\d`, `\s` and `\b` without `re.ASCII` (they
  cover Unicode in Python), a lookbehind, a flags value that is not one of those constants, and `bytes` patterns. The
  `regex` module is not read. The Java preset reports the same as `RegexPartDefect` and
  `BacktrackingRegex`, the Kotlin preset as `kotlin-source/RegexPartDefect` and
  `kotlin-source/BacktrackingRegex`.
- `compatibility-shim` reports four ways to keep an old name alive: a module-level `def
__getattr__` that warns or maps removed names to new ones (a PEP 562 lazy import through
  `importlib.import_module` is not a shim), a `warnings.warn` (or `warn_explicit`) call whose category
  or first argument is `DeprecationWarning`, `PendingDeprecationWarning`, `FutureWarning` or a class
  named `...DeprecationWarning`, a `@deprecated` decorator
  (`typing_extensions`, `warnings`, `deprecated`, `deprecation`, or a project one) on a function
  or class, and a top-level `OldName = NewName` statement where `NewName` is a function or class
  defined in the module or a name imported with `from ... import`, when the alias casing matches the
  target (a lowercase `backend_class = Backend` is a configuration value). Underscore-prefixed names
  (`_Alias`, `Public = _Private`, `__version__`), a name published in `pyproject.toml`
  `[project.scripts]`, `[project.gui-scripts]` or `[project.entry-points]`, aliases inside `if`, `try`, functions and classes (the
  `try: import fast / except ImportError: fast = slow` fallback and `__radd__ = add`) and test
  files are skipped. A finding on a line the change touches is new (see Touched code), so only a
  shim the change adds or edits fails. mypy's `deprecated` and pyright's `reportDeprecated` (the Deprecated APIs row)
  report a call to a deprecated name; this rule reports the definition that keeps one alive. A
  published library that has to keep a deprecation takes an exception for its public modules.
- `ERA001` finds commented-out code by a heuristic: a comment that parses as a statement. Prose
  that happens to parse is reported too (a label such as `Contact: someone`, a formula, a bare
  `name: value` note); reword it, or add an exception for the file.
- The `S` group is selected by code, without the rules left off below; `S324`, `S501`,
  `S113`, `S301`, `S302`, `S506`, `S307`, `S102`, `S202`, `S201`, `S306`, `S108`, the XML rules
  `S313`-`S319`, the TLS rules `S323`, `S502`-`S505`, `S507`-`S509`, `S701`, `S702`, `S704`, `S308`
  and the legacy protocol rules `S312`, `S321` each carry the safe form. The XML fix, `defusedxml`,
  is a dependency, and strict mypy wants `types-defusedxml` next to it.
- `S` rules left off (they flag idiomatic code): `S101` (`assert`, used by the tests that nitpicker
  requires), `S608` (replaced by `sql-string-formatting`), `S103` and `S104` (file modes and binding `0.0.0.0` in a server), `S105`-`S107` (the
  `hardcoded-secret` rule above does the same with fewer false positives), `S310` (`urlopen` of a
  fixed URL), `S311` (`random` for non-crypto use, which the domain rule covers), `S601`, `S603`,
  `S606` and `S607` (see above), and `S110`/`S112` (replaced by `swallowed-exception`).
- Other rules of the selected groups that are left off: `TRY003` (long messages in `raise`),
  `TRY300` and `TRY301` (`else` after `try`, `raise` inside `try`), and, for `PT`, `PT009` and `PT027` (`unittest` assertions, which `unittest`
  projects use by design). `PT011` and `PT030` ask for a `match` or a more specific class.
- The pitfall groups `ASYNC`, `DTZ`, `LOG`, `PLE`, `PLW` and `T10` list every stable code of
  ruff 0.16.8 (the version CI pins) except these, each with its reason at the end of
  `nitpicker-ruff.toml`: `PLW1641` (equality without a hash: a mutable class may be unhashable on
  purpose), `PLE0116` (`continue` in `finally`, which ruff reports only below Python 3.8, and the
  lint always passes `--target-version py38` or later), and the codes another selected rule
  already reports at the same site: `PLE1132` (`PIE804`), `PLE1300` and `PLE1307` (`UP031`,
  `UP032` and `F509`), `PLE1310` (`B005`) and `PLW0711` (`B030`). Every selected pitfall code has
  its own allowed form (`rules/hints/pitfalls/`). All of them apply to test files too, except
  `DTZ`, whose findings are dropped there like `ARG`.
- `ASYNC`: inside `async def`, sleep with `await asyncio.sleep(...)`; call HTTP through an async
  client (`httpx.AsyncClient`) and processes through `asyncio.create_subprocess_exec`; read files
  and check paths with `anyio.Path` or `await asyncio.to_thread(...)`, and read `input` with
  `await asyncio.to_thread(input, prompt)`. A timeout scope holds an `await` (`ASYNC100`). An
  `async def` takes no `timeout` parameter (`ASYNC109`, from Python 3.11 for asyncio): the caller
  bounds it with `async with asyncio.timeout(...)`, the one way that composes through every call
  below it; a method that overrides a base signature takes `@typing.override`, and a wrapper of
  `asyncio.timeout` names its parameter otherwise (`delay`). Wait on an `asyncio.Event` instead of
  a sleep loop (`ASYNC110`). For trio and anyio: await `trio.sleep`, `trio.lowlevel.checkpoint()`
  for a bare yield and `trio.sleep_forever()` for an indefinite wait. These are local checks:
  `ASYNC100` does not follow a checkpoint through helpers.
- `DTZ`: pass the zone everywhere a datetime is made: `datetime(2026, 1, 1, tzinfo=timezone.utc)`,
  `datetime.now(tz=timezone.utc)` (for `now()`, `today()` and `utcnow()`),
  `datetime.fromtimestamp(value, tz=timezone.utc)` (for `utcfromtimestamp` too) and
  `datetime.max.replace(tzinfo=timezone.utc)` (`datetime.min` likewise). Parsing (`DTZ007`) uses
  `%z`, attaches the known zone with `.replace(tzinfo=...)`, or reads a date-only or time-only
  string with `date.fromisoformat` or `time.fromisoformat`. A date comes from
  `datetime.now(tz=zone).date()` (`DTZ011`) or `datetime.fromtimestamp(value, tz=zone).date()`
  (`DTZ012`) with the zone the date is meant in, since `date.today()` is the server's local date.
  A naive civil time that is meant takes a path exception. Domain code reads no clock at all
  (`clock-now`), so the `datetime.now(...)` forms belong in adapters and the composition root.
- One finding per site. Where a nitpicker rule already reports the same problem, the ruff finding
  is dropped: `DTZ002`, `DTZ003`, `DTZ005` and `DTZ011` on a `clock-now` (domain code) or
  `real-clock-in-test` line, so the one finding left names one fix (inject the clock, or freeze
  it); `ASYNC110` on the `while` loop around a `sleep-in-test` call; `PLE1507`, `PLW1507` and
  `PLW1508` on a `process-env-access` line (read the environment in the composition root, where
  these report with their own forms); and `PLW0129` on a `tautological-assert` line. Among ruff's
  own rules, `LOG015` owns the `G010` of `logging.warn`, `ASYNC230` and `ASYNC240` own the `PTH`
  finding of the same call, and `PLE0115` owns the `PLW0602`/`PLW0603` of its `global`.
  `ASYNC251` is not reported in test files, where `sleep-in-test` owns sleeping. The rules script
  lists its sites (`rules-allowances.json`) and `rules/filters/ruff-allowed-forms.mts` drops
  them, but only while the owning finding survives `python.exceptions`: an exception for
  `clock-now` on a path brings `DTZ005` back there.
- `LOG`: create loggers with `logging.getLogger(__name__)` (not `logging.Logger(...)`, `__file__`
  or `__cached__`) and log through them, not the root logger (`LOG015`). `logger.exception(...)`
  and `exc_info` belong inside an `except` handler, without `exc_info=False` (use
  `logger.error(...)` then); use `logging.WARNING`, not `logging.WARN`.
- `PLE` and `PLW` check invalid operations and suspicious code: special-method signatures and
  return types, `__all__` of strings, `global` and `nonlocal` declarations (remove them and pass
  the value in), logging argument counts, `os.getenv` types, a loop variable overwritten in its
  body (bind a new name), an exception built and not raised, a lock made inside `with`, nested
  `max`/`min`, `subprocess.run` without `check` (`check=True`, or `check=False` with the
  return code handled) and `open()`, `Path.open()`, `read_text()` or `write_text()` in text mode
  without an `encoding` (`PLW1514`: pass `encoding="utf-8"`, or `encoding="locale"` where the
  platform encoding is meant). `PLW0108` asks to pass the function itself (`key=str`); a lambda that must
  look a name up at call time takes an exception. `T100` rejects committed debugger imports and
  breakpoints.
- The advice follows the project when two forms are valid. Pytest style: the parentheses of
  `@pytest.fixture` (`PT001`) and marks (`PT023`) and the shape of `parametrize` (`PT006`,
  `PT007`) are read from the project's `[tool.ruff.lint.flake8-pytest-style]` table (`pyproject.toml`,
  `ruff.toml`; from the head checkout for both sides of a comparison, so editing the table does not
  turn unchanged tests into new findings), and where it sets nothing from the majority of the
  project's own test code
  (`rules/libraries/pytest-style.mjs`); a tie leaves ruff's default. Ruff gets the result as
  `--config` flags, so the gate and the advice agree. Logging and validation: `project-libraries.mjs`
  reads the dependencies (`pyproject.toml`, `Pipfile`, `requirements*.txt`) and words the logging
  advice for structlog (`logger = structlog.get_logger()`, `logger.info("loaded", count=count)`) or
  loguru (`logger.info("Loaded {}", count)`), and the boundary advice for pydantic (`model_validate`),
  msgspec, cattrs or marshmallow. The rules stay the same for every project: `%s` arguments
  rather than an f-string, and a validator in `adapters/`; only the example differs. The same
  module is the place to swap in the conventions work's library detection.
- Pytest-specific rules read the project: `uncollected-tests` applies when the test runner is
  pytest and reads the whole collection configuration from `pytest.ini`, `pyproject.toml`
  (`[tool.pytest.ini_options]`), `tox.ini` or `setup.cfg`: `python_files`, `python_classes`,
  `python_functions`, `testpaths`, `norecursedirs`, and `--ignore`, `--ignore-glob`, `--deselect`,
  `-k` and `-m` in `addopts`; a `collect_ignore` in `conftest.py` counts as well. It reports a test
  that pytest will not run and says why: a file that matches no `python_files` pattern, a file or
  folder excluded by `norecursedirs`, `--ignore` or `collect_ignore`, a class that matches no
  `python_classes` pattern or has an `__init__`, a function that matches no `python_functions`
  pattern, a test deselected by `--deselect`, `-k` or `-m` (a `-m` expression matches marker
  names exactly, from the function, its class and the module's `pytestmark`). For `unittest` it reports a file named like
  a test file (`tests.py`, `*_test.py`) that its default `test*.py` discovery does not find. `test-helper-in-source` reports `testing.py`, `testutils.py`,
  `fixtures.py` and the folders `testing/`, `testutils/`, `test_utils/`, `test_helpers/`,
  `test_support/`, `test_fixtures/` and `fixtures/` inside a source root.
- `skipped-test-without-reason` reports a test that silently does not run: `@pytest.mark.skip`,
  `skipif` and `xfail` without a reason (a `reason=` keyword, or the positional message of `skip`;
  a reason that is an empty string does not count), `pytestmark = ...` the same way,
  `pytest.skip()` and `pytest.xfail()` without a message, `@unittest.skip*` and
  `@unittest.expectedFailure` without a reason, `self.skipTest()` and `raise SkipTest` without a
  message, and a test with an `if condition: return` (or `return None`) anywhere in its own
  body. The subject names the form, so the message says which one to fix; the allowed form is a skip on a real condition with a reason
  (`switched-off-test` below reports the unconditional ones). `sleep-in-test` (TypeScript:
  `nitpicker/no-fixed-sleep-synchronization`) reports `time.sleep`, `asyncio.sleep`, `trio.sleep`,
  `anyio.sleep` and `gevent.sleep` with a delay other than a literal `0` (`asyncio.sleep(0)` only
  yields), also through a star import (`from time import *`), and Playwright's `wait_for_timeout`.
  It ignores tests that patch the sleep or freeze the clock, and follows the project's own helpers
  that sleep, star imports included. A poll is the allowed form, so a sleep is not reported in the
  body of a `while` loop of the same function with a condition, of a `while True` (or `while 1`)
  loop that reads the clock (`time.monotonic()`, `time.perf_counter()`, `time.time()`,
  `datetime.now()`, `loop.time()`, trio's or anyio's `current_time()`) as a deadline, or of a `for`
  loop whose body leaves early under a condition (a `break` of that loop or a `return` inside an
  `if`, `try` or `match`, as in `for _ in range(50): if ready(): break`). A `while True` loop
  without a clock read is reported, as in the Java and Kotlin presets, because nothing bounds it. A
  `for` loop that only repeats the wait, the `else` of a loop and a comprehension are reported, and
  so is `wait_for_timeout` in a loop, because Playwright's `expect` already polls. As in the Java
  preset, a sleep in code that runs off the test's path is not reported: a function or lambda
  handed to a thread or executor (`Thread(target=...)`, `Timer`, `submit`, `run_in_executor`,
  `asyncio.to_thread`, `start_new_thread`) or used as a mock's `side_effect` (keyword or
  assignment). `negative-wait-in-test` (Java: `NegativeWaitInTest`; TypeScript: the timeout-based
  negative assertion of `nitpicker/no-fixed-sleep-synchronization`) reports a wait that the test
  expects to run out: `assert not event.wait(0.5)`, `lock.acquire(timeout=1) is False`,
  `assertFalse(x.wait(...))`, and the first call with a delay (`timeout=`, `asyncio.wait_for(x,
t)`, `asyncio.timeout(t)`, `fail_after(t)`, `wait(t)`) inside `pytest.raises` or `assertRaises`
  of `TimeoutError`, `queue.Empty` or `TimeoutExpired`. Such a test passes only after the full
  delay. A delay of `0` or `None` is not reported. Only a real wait counts: a `wait`, `wait_for`,
  `get`, `join`, `acquire`, `result` or `communicate` call, a `timeout` or `fail_after` scope, a
  `subprocess.run`-style call with a `timeout`, or a project helper named `wait_*`, `*_until` or
  `poll*` called with `timeout=`. A call on something the test binds to a mock (`Mock()`,
  `MagicMock()`, `patch(...)`, or whose `side_effect` or `return_value` it sets) waits for nothing;
  the binding is matched by its full path (`self.api` mocked leaves `self.jobs` real), and the one
  that counts is the last assignment before the call, so a name rebound from a mock to a
  `Queue()` waits again. `assert not proc.wait(timeout=5)` on a `Popen` checks an exit code of 0. `real-clock-in-test` and `random-in-test` skip a
  file that uses `freezegun`, `time_machine`, a patched clock, a seed or a `random.Random(...)`, and
  look at the fake per test function, not per file. `network-in-test` skips files that use
  `responses`, `respx`, `requests_mock` and similar or patch the client, and tests under
  `integration`, `e2e` and the like. The Java and Kotlin presets have the same three checks as `RealClockInTest`,
  `RandomInTest` and `NetworkInTest`. `tautological-assert` covers `assert True`, `assert x == x`,
  `assert 1`, `assertTrue(True)`, `assertEqual(x, x)`, `assertGreaterEqual(x, x)`,
  `assertIsInstance(x, object)` and the like: asserts that cannot fail. `float-equality-in-test`
  reports a non-integral float literal (`0.3`, `-2.5`, `1e-3`) on one side of `==` or `!=` in an
  `assert`, in `assertTrue`/`assertFalse`, or in `assertEqual`, `assertNotEqual` and the typed
  `assert*Equal` forms, also inside a list, tuple or dict literal (the forms `pytest.approx` takes).
  Integral literals (`1.0`) and infinities are exact and stay allowed, and a side wrapped in
  `approx(...)` is not checked.
- `weak-assertion` covers the asserts that pass for almost any value, in test files: a presence
  check (`assert x`, `assert not x`, `assert x is not None`, `assert x != None`, `assertTrue(x)`,
  `assertFalse(x)`, `assertIsNotNone(x)`) on a name, attribute or subscript, where a predicate call
  such as `assert path.exists()` is not reported; a non-empty check (`assert len(x) > 0`,
  `len(x) >= 1`, `len(x) != 0` in either order, `assert len(x)`, `assert x != []`,
  `assertGreater(len(x), 0)`, `assertNotEqual(len(x), 0)`); and a call check that pins no arguments (`assert m.called`,
  `assert m.call_count > 0`, `m.assert_called()`, `m.assert_awaited()`, and `assert_called_with`
  and its siblings when every argument is `ANY`). A positive presence check is not reported when
  the same expression is used again later in the same function, because it narrows the type for
  the lines that follow. `assert not m.called` and `assert_called_once()` are not reported. The
  allowed form asserts the exact value, length or call arguments.
- `switched-off-test` reports a test that never runs or can never fail, where
  `skipped-test-without-reason` reports the same forms without a reason (one finding per site, never
  both). It reads every file of the test area (`conftest.py`, test folders and collected files), so
  a skip in a fixture, a hook or a helper module counts. Forms:
  - marks with a reason: `@pytest.mark.skip(reason=...)` (any reason, `"todo"` and `"."` included)
    and `@unittest.skip("...")`, on a function or a class, in `pytestmark` (an assignment, an
    annotated assignment or `+=`), in `pytest.param(marks=...)`, held in a module variable
    (`OFF = pytest.mark.skip(reason="x")` then `@OFF`, `pytestmark = OFF`, `marks=OFF`), and
    added by `item.add_marker(...)`, `request.applymarker(...)` or `request.node.add_marker(...)`
    when the call is not behind a real condition;
  - `skipif`, `skipIf` and `skipUnless` whose condition folds to a constant: a literal, an
    expression over literals (`1 == 1`, `not False`, `True and True`, `-1`, `bool(1)`, `...`), a
    string that parses to one (`"1 == 1"`, `"1"`; pytest evaluates string conditions), a module
    constant assigned once (`FLAG = True`), and `sys.version_info` compared with a tuple that the
    lowest supported Python (read from `requires-python`, at least 3.8) already decides
    (`sys.version_info < (2,)`);
  - `xfail(run=False)` and an `xfail` that is not strict. It is strict with `strict=True` or any
    value that does not fold to a falsy constant (`strict=1`, `strict=is_strict()`), or when the
    pytest configuration sets `xfail_strict` in the ini section or through `-o xfail_strict=true`
    or `--override-ini` in `addopts` (an inline `; comment` is ignored). `strict=0`, `False`,
    `""` and `not True` are never strict, and `strict=None` takes the configuration. The
    configuration read is the one at the project root: a monorepo with a pytest configuration per
    sub-project is not read per file;
  - a statement that skips with a message: `pytest.skip("...")`, `pytest.xfail("...")`,
    `self.skipTest("...")` or `raise SkipTest("...")`, in a test, a fixture (every fixture, used or
    not), a `pytest_*` hook, a setup method (`setUp`, `setUpClass`, `setUpModule`, `setup_method`
    and the like) or the module itself, when nothing makes it conditional. A `with`, `try` or loop
    around it does not make it conditional, and neither does an `if` with a literal condition or
    one whose every branch skips (`if a: skip() else: skip()`); an `if` with a real condition, or
    with a branch that does something else, is a real condition.

  A skip on a real condition (`skipif(sys.platform == "win32", reason=...)`,
  `pytest.importorskip("numpy")`, `@unittest.skipUnless(HAS_DATABASE, "...")`, a conditional
  `pytest.skip(...)`) is allowed. `@unittest.expectedFailure` stays with
  `skipped-test-without-reason`. The message follows the TypeScript
  `nitpicker/no-switched-off-tests`, which folds literal conditions the same way (`skipIf(1 === 1)`,
  `runIf(!false)`): delete the test or make it run. A project that must keep a permanent skip lists
  the file in a `python.exceptions` entry for `switched-off-test`.

- `conditional-assertion-in-test` is the Python form of `vitest/no-conditional-expect`. In a test
  function of a collected test file (`testFiles`; test functions and methods are found the way
  pytest collects them: inside module level `if` and `try` blocks and in nested `Test*` classes
  too) it reports the first assertion inside each outermost `if` (also a conditional expression),
  `for`, `async for`, `while`, `match`, `except` handler, comprehension, `and`/`or` operand or
  block that swallows assertion errors, once per construct, with the test and the construct as
  subject (`TestOrders.test_total: for`; a `unittest.TestCase` adds ` (unittest)` and gets advice
  for separate test methods instead of `parametrize`). The assertions are the ones
  `test-without-assertion` knows: `assert`, `raise AssertionError`, `self.assert*` and other
  `assert*` calls, `pytest.raises`, `warns`, pytest-check, imported assertion libraries, the
  project's assertion helpers and the assertion functions of the same file. Allowed:
  - `@pytest.mark.parametrize` with an unconditional assertion; a loop or branch that only builds
    data before an unconditional `assert`; `with` blocks (`with pytest.raises(...)`);
    `assert all(...)`; assertions in a `try` body, `else` or `finally`;
  - a branch that can only fail or skip the test: `pytest.fail`, `self.fail`, `raise`,
    `assert False`, `pytest.skip` and `self.skipTest` are not assertions, so
    `if r is None: pytest.fail("none")`, `except OSError: pytest.fail("no")` and a conditional
    skip stay quiet; and an `if`/`match` whose other branches all fail, raise or skip
    (`if feature(): assert x else: pytest.skip("no feature")`, a `case _: pytest.fail()`),
    whose assertion always runs;
  - a loop that cannot run zero times: `range(3)`, `range(1, 10, 3)` or a comprehension over one
    (a literal, positive count; `range(0)` and `range(n)` are reported), and a `subTest` loop over a
    literal non-empty table (a list, tuple, set or dict literal without `*` or `**` elements, or a
    module-level name bound once, plain or annotated, to one and never rebound, shadowed, mutated or
    declared `global` anywhere in the module), where `unittest` has no table API. A plain `for` over a literal table is still reported:
    use `parametrize`. A `break` or `return` inside a fixed-count loop can still skip an assertion;
    that is a known limit.

  A loop in a same-file helper that a test calls is reported like one in the test, whether the
  helper sits at module level or is a method of the test class called through `self` (and helpers
  that those call): an empty collection passes silently wherever the loop is. The finding names
  the calling test and sits on the assertion in the helper. A helper that no test calls and a
  helper with branches only are not reported (a branch is judged at the call).

  Also reported, as the construct they use: an assertion statement that is a ternary or an
  implication (`assert f() if g() else True`, `assert not g() or f()`, also as the argument of
  an assertion call or a helper such as `check(f() if g() else True)`); `a == 1 or a == 2` and
  `x is None or x > 0` are checks of a value and stay quiet. `with contextlib.suppress(Exception)`
  (also `BaseException`, `AssertionError` or a tuple with one of them) around an assertion, and a
  `try` whose handler catches those errors without re-raising or failing, swallow the failure
  (`suppress`); `blind-suppress` still reports the `suppress(Exception)` call itself. A nested
  function or lambda counts where the test calls it or hands it to a call (`map`, a runner): an
  assertion in a nested function that the test calls in a branch or loop is reported as that
  construct, and one that nothing calls is no assertion (`test-without-assertion`). Likewise a
  function of the same file that asserts (`def check_it(x): assert x`, or a method of the same
  class called through `self`) is an assertion helper for that file, with the same position rules;
  the project-wide helpers still need three test files to vote them in. An `unittest` `subTest`
  loop is a loop: it is reported as `subTest`, because an empty iterable runs no case and passes
  without asserting anything (unless the table is literal and non-empty), where an empty
  `parametrize` list reports a skipped test; a suite without `pytest` accepts it with a
  `python.exceptions` entry. An `assert` in an
  `except ... as error:` handler that reads `error` is left to ruff `PT017`, which reports it
  already (use `with pytest.raises(...) as info:`), so no site gets two findings.

- Dropped callbacks and messages set after the assertion do not apply to Python. A call statement
  whose result is a callable (`make_check(1)`) is legal and common (decorator factories, context
  managers, `functools.partial`), the tests have no lambda whose target returns `None` that swallows a
  built callable the way a Java `ContextConsumer` lambda does, and `assert x, "message"` and
  `pytest.raises(..., match=...)` put the message before the check. The Java, Kotlin and TypeScript
  forms are `DroppedCallbackInTest`, `MessageAfterAssertion` and `nitpicker/no-dropped-test-callback`.

- Focused tests: pytest has no `only` marker, and a run that is narrowed another way is reported.
  `-k`, `-m`, `--deselect`, `--ignore`, `--ignore-glob`, `testpaths`, `norecursedirs` and
  `collect_ignore` in the configuration are reported per hidden test by `uncollected-tests`, and
  the gate's own test runs keep the `-k`, `-m` and `--deselect` of `addopts` and drop `--maxfail`, `-x`,
  `--sw`, `--co` and rerun options (`adapters/test-runs/pytest-pins.mjs`), so a narrowed
  configuration does not run the hidden tests. Each test pytest deselects in the run is in the report
  (`adapters/test-results/deselected-tests.mts`); `--quick` runs no tests and reports what the source shows.

- `retry-in-test` (Java and Kotlin: `RetryInTest`; TypeScript: `nitpicker/no-test-retry`) reports a
  retry set in test code: the `flaky` mark of pytest-rerunfailures, pytest-retry and the `flaky`
  package (`@pytest.mark.flaky(reruns=3)`, `@pytest.mark.flaky(retries=2)`, a bare
  `@pytest.mark.flaky`, in `pytestmark`, in `pytest.param(..., marks=...)` or added with
  `add_marker` or `applymarker`, also by the name `"flaky"`), the `flaky` package's `@flaky`
  decorator, and a tenacity, backoff, stamina, retry or retrying retry decorator on a test function
  or method. A literal `reruns=0`, `retries=0` or `max_runs=1` is not a retry. A retry decorator
  on a function whose name does not start with `test`, such as a helper that polls, is not
  reported. The marks override the
  `-o reruns=0` pin, so the test run backs the rule up: a test that fails and then passes on a
  later attempt (a `rerun` or `retried` report, or a second setup or call of the same test)
  counts as failed, with the first failure in the message. pytest-rerunfailures, pytest-retry and
  the `flaky` plugin are covered, also under xdist, and so is a `retries` value in the config of
  pytest-retry, which is not pinned. That run-time failure is `tests/tests-failed`, so an exception
  for `retry-in-test` does not lift it. Only the rule sees a retry decorator, which retries inside
  the test call, and the forms under unittest, nose2 and Django, which run no retry plugin.
- `mocked-subject-in-test` (Java and Kotlin: `MockedSubjectInTest`; TypeScript:
  `nitpicker/no-mocking-subject-under-test`) reports a test that replaces the code it is named after.
  The subject is the module a test file is named for (`tests/test_cart.py` or `cart_test.py` for the
  one project module `cart.py` or `cart/__init__.py`, or the one of them the test imports). Reported:
  `patch`, `mocker.patch`, `patch.multiple` or `monkeypatch.setattr` of a function or class the
  subject module defines (`patch("shop.cart.total")`, `patch("shop.cart.Cart.total")`);
  `patch.object` or `monkeypatch.setattr` on the subject module, on one of its classes, or on an
  instance of one (built in the test or returned by a fixture of the file); a method of such an
  instance replaced by a `Mock`; and `Mock(spec=Cart)` or `create_autospec(Cart)`. Patching what the
  subject imports (`patch("shop.cart.requests.get")`, the usual Python seam), a module constant
  (`patch("shop.cart.LIMIT", 1)`) or another module is not reported; `patch-misses-lookup` covers
  patch targets that miss. Allowed: pass the collaborators in and give the test a fake of them, and
  test a helper through the public function that calls it.
- `internal-module-patch` (Java and Kotlin: `StaticMockOfProjectType`; TypeScript:
  `nitpicker/no-internal-module-mocks`) reports, in a test file, a patch of the project's own code:
  `patch`, `patch.object` and `patch.dict` (also through `mocker`, the pytest-mock fixture) and
  `monkeypatch.setattr` whose target is a function, class or method of a module under the
  source roots, and `patch.dict` of a dictionary of one (`patch("shop.billing.client.send")`,
  `monkeypatch.setattr(billing_client, "send", fake)`, `patch.dict(config.SETTINGS, {...})`). The module the test is named after is left to
  `mocked-subject-in-test`. Allowed: patching third-party and standard-library targets (`time.sleep`,
  `requests.get`, `os.environ`), a module constant (`monkeypatch.setattr(settings, "DEBUG", True)`), and
  passing a fake through a parameter or constructor
  (`Checkout(FakeMailer()).pay()`). An exception fits only for code that cannot take a parameter, such as a
  module-level singleton read at import time or a framework hook.
- `mock-without-spec` (the Kotlin preset's `RelaxedMockInTest` covers the MockK form, a relaxed mock) reports, in a test file, a mock of project code
  that accepts any call. A `Mock`, `MagicMock`, `AsyncMock`, `NonCallableMock` or
  `NonCallableMagicMock` with no spec (no first argument, `spec`, `spec_set` or `wraps`), passed
  where a project class is expected: an argument of a call to a project function, class or class
  method whose parameter (or dataclass field) is annotated with a project class (`Mailer`,
  `Mailer | None`, `Optional["Mailer"]`), passed straight, through a local name or `self.` attribute
  bound to it, or through a fixture of the file that returns it. Also `patch`, `patch.object`,
  `mocker.patch` and `mocker.patch.object` whose target is a project function, class or method
  (followed through `from ... import`), with none of `autospec`, `spec`, `spec_set`, `new` or
  `new_callable` (`autospec=False` counts as none). Not followed: fixtures from `conftest.py`, an
  inherited `__init__` or inherited dataclass fields, and `patch.multiple`. A patch that
  `patch-misses-lookup` reports is left to it. A mock of a library type, and a mock of the
  module the test is named after (`mocked-subject-in-test` reports that), are not reported. Allowed:
  `Mock(spec=Mailer)`, `create_autospec(Mailer, instance=True)`, `patch(..., autospec=True)`, a
  `new=` value, or a hand-written fake. TypeScript, JavaScript and Java have no counterpart: a
  `vi.fn()` is one function rather than an object that grows attributes, TypeScript checks a mock
  against the type it is passed as, and a Mockito mock is always made from a class.
- `patch-misses-lookup` reports a patch of a name where it is defined (`patch("shop.mailer.send")`,
  `mocker.patch`, `monkeypatch.setattr("shop.mailer.send", ...)`, `patch.object(mailer, "send")`),
  when a production module the test imports bound the name at import time with
  `from shop.mailer import send`: that module keeps the original, so the patch does not reach the
  code under test. Not reported when the file also patches the name in that module, when the
  module imports the name inside a function (looked up at call time) or under `if TYPE_CHECKING:`,
  or for the module the test is named after. The modules counted are the ones the test file
  imports itself (`import shop.checkout`, `from shop import checkout`, `from shop.checkout import pay`). Allowed: patch where the name is looked up (`patch("shop.checkout.send")`), or
  have the module import the module (`from shop import mailer`, then `mailer.send(...)`). The
  other presets have no counterpart: ES module imports are live bindings, and the JVM has no
  module-level names.
- `untested-round-trip` (TypeScript and JavaScript: `nitpicker/untested-round-trip`; Java and
  Kotlin: `pmd/UntestedRoundTrip`) reports two public module-level functions of one production
  module (also inside `if` and `try` blocks), or two public methods of one class or nested class
  (class and static methods too), that turn values into each
  other, when no test calls both. Pairs differ only by a direction word: `to_X`/`from_X`,
  `dumps`/`loads`, `dump`/`load`, `encode`/`decode`, `serialize`/`deserialize`,
  `marshal`/`unmarshal`, `parse`/`format`, `pack`/`unpack`, `encrypt`/`decrypt`,
  `compress`/`decompress`, `escape`/`unescape`, alone or with the same rest (`encode_token`/
  `decode_token`); `to_string`/`from_string` is not a pair. A test is one `test...` function or
  method of a test file; the functions, methods and fixtures of test files that it calls or takes
  as a parameter count, directly or through each other, and names match by name
  (`Order.from_dict(order.to_dict())`). Not
  reported: `_`-prefixed names, stubs (`...`, `pass`, `raise NotImplementedError`),
  `@abstractmethod`, `@overload` and properties, and classes based on `Protocol` or `ABC`. The
  finding is on the later definition. Allowed: `assert Order.from_dict(order.to_dict()) == order`
  with values that need escaping or mapping. An exception goes in `python.exceptions`.
- `global-state-leak-in-test` (Java and Kotlin: `GlobalStateLeakInTest`; TypeScript:
  `nitpicker/fake-timers-require-restore`) reports, in a test file, a direct change to process-wide state that nothing
  puts back: `os.environ[...] = ...`, `del os.environ[...]`, `os.environ.update`, `setdefault`, `pop`, `popitem` and
  `clear`, `os.putenv` and `os.unsetenv`, `time.tzset()`, `locale.setlocale(category, value)` (the one-argument query
  is not a change), and an assignment to an attribute of an imported project module or class (`settings.DEBUG = True`).
  `monkeypatch.setenv`, `monkeypatch.setattr` and `mock.patch.dict(os.environ, ...)` are the allowed forms: pytest and
  `mock` undo them. A direct change counts as restored when the same state is set again in a `finally` of the same
  function, after `yield` in a fixture, in `tearDown`, `tearDownClass`, `asyncTearDown`, `teardown_method`,
  `teardown_class`, `teardown_function`, `teardown_module` or `tearDownModule` (or a function one of them calls), or
  by `importlib.reload` of the module; a cleanup the function registers (`addCleanup`, `request.addfinalizer`,
  `enterContext`, `ExitStack.callback`) counts when its arguments name the state (`os.environ.pop`) or a function
  that restores it, and that function itself is a restore site. A change inside `with mock.patch.dict(...)` or a
  function decorated with `@mock.patch.dict(...)`, in a `pytest_*` hook, or at the top level of a module (it runs
  once, at import) is not reported, and in a test-support module without tests a restore anywhere in the module
  counts. `process-env-access` does not run on tests, so it does not overlap.
- `shared-test-state` (Java and Kotlin: `SharedTestState`; TypeScript: `nitpicker/no-shared-test-state`) reports,
  in a test module, a change to state that every test of the module or class shares: a call of `append`, `extend`,
  `insert`, `remove`, `pop`, `clear`, `update`, `add`, `discard`, `setdefault`, `sort` and the like, an item
  assignment or `del` on a module-level list, dict or set (a literal, a comprehension, `list()`, `dict()`, `set()`,
  `bytearray()`, `collections.defaultdict`, `OrderedDict`, `Counter` or `deque`), a rebinding of a module name through `global`, the
  same changes to a mutable class attribute of a test class through `self`, `cls`, the class name or `type(self)`,
  and a rebinding of a class attribute through the class (`TestCart.count += 1`). It is reported in a test function or
  method, in `setup_method`, `setUp`, `setup_function` and their teardown pairs, in a function-scoped fixture, and in
  a function of the module (or a method of the class) that a test calls. Not reported: state that one of those
  hooks or a function-scoped fixture resets before or after every test (`.clear()`, `[:] = ...`, a `global`
  rebinding, or `self.items = []`, which gives each test its own attribute), writes in `setup_module`,
  `setup_class`, `setUpClass` and session, module or class fixtures (set-up done once), a local of the same name,
  and modules without tests. A `self.count = 1` in a test sets an attribute of that test's own instance, so it is
  not reported.
- `server-or-container-per-test` (Java and Kotlin: `ServerOrContainerPerTest`; TypeScript:
  `nitpicker/no-server-or-worker-per-test` and `nitpicker/no-node-process-per-test`) reports a
  container, server, process or git repository started for each test: a `testcontainers` class
  named `*Container` or `DockerCompose`, `uvicorn.run` or `uvicorn.Server`, `subprocess.Popen`,
  `asyncio.create_subprocess_exec`, `multiprocessing.Process`, an `http.server`, `socketserver`,
  `werkzeug` or `wsgiref` server, `aiohttp.web.run_app`, `git.Repo.init`/`clone_from`, `pygit2`
  or `dulwich` repository creation, or a `subprocess.run`-style `git init`/`git clone` (also after
  `-C path`). A process the function waits for (`.wait()`, `.communicate()`) is a short command,
  not a server, and is not counted. It is reported in a fixture with the default `function` scope
  that runs two or more times: the tests that request it by parameter, `usefixtures` or a module
  `pytestmark`, the cases of a literal `parametrize`, the `params` of the fixture, the
  function-scoped fixtures that request it, and every test in reach of an `autouse` fixture. A
  test counts for the closest fixture of that name (its class, its module, then the nearest
  `conftest.py` above it), so a fake that overrides it lower down takes those tests away. It is
  also reported in `setup_method`, `setUp`, `asyncSetUp` of a test class and `setup_function`,
  and when two or more tests of one module or class make the same call with the same arguments.
  A fixture with a wider `scope` and a fixture used once are not reported. Fixtures that a
  `conftest.py` loads from another module (`pytest_plugins`, a star import) and
  `request.getfixturevalue(...)` are not followed.
- A test function with no assertion is not checked here; the conventions work owns it, together
  with the detection of the project's own assertion helpers.
- Touched code: a new finding is reported per site, and the rules in `touched-rules.mjs` (every
  `python-rules` id, and ruff's `BLE001`, `ERA001`, `PLR2004`, `PLW0602`, `PLW0603`, `S102`, `S307`,
  `S602`, `S604`, `S605`, `T201`, `T203`) are strict: a finding on a line the change adds or edits
  is new even when the base had a finding of the same rule in that file, so code that is touched
  is held to the rule while untouched legacy stays baselined. The repeats of one subject in a file
  are numbered `#2`, `#3`, and base and head repeats are paired by line, so a new site never hides
  behind an old one and the new one is the one on the added line. A line ruff format or black only
  reformatted is not an edited line.
- Deprecation: mypy runs with `--enable-error-code deprecated` when it is version 1.14 or later (the
  code does not exist before), and the generated pyright config sets `reportDeprecated` to
  `error`, so using an API marked `@deprecated` is a finding in each checker.
- Integer overflow on a "no limit" maximum (`MaxValueOverflow` in the Java and Kotlin presets,
  `go-rules/max-value-overflow` in Go) does not apply to Python: `int` has arbitrary precision, so a sum never wraps.
- `unchecked-response-json` reports `.json()` on the result of `requests.get`, `post`, `put`, `patch`, `delete`,
  `head`, `options` or `request`, `httpx` module calls, and calls on a `requests.Session` or `httpx.Client` or
  `AsyncClient` variable of the same function (also a chained `requests.get(url).json()`), when nothing has read the response before (no `raise_for_status()`,
  `status_code`, `ok`, `headers`, no function that is handed the response) and the read is not inside a `try` with an
  `except`. An error page from a proxy or gateway is HTML, so `.json()` raises an opaque `ValueError` and the status is lost.
  Call `raise_for_status()` first, or read `.text` and parse it in `try`. aiohttp is not covered. Test files are skipped.
- `nan-only-guard` reports `math.isnan(x)` (also `numpy.isnan`) on a local with one assignment, `x = float(text)`, when the
  function never calls `math.isfinite` or `math.isinf`, never mentions `math.inf` and never compares `x` with `<`, `>`,
  `<=` or `>=` (an `if not isnan(x):` that only calls `add` or `append` on the value is a filter and is not reported): `float("inf")` and `float("1e999")` pass an `isnan` check, so the value goes on as a limit or an amount.
  A float division is not reported, since Python raises `ZeroDivisionError` for it. Check `math.isfinite(x)`. Test files
  are skipped.
- `index-bound-off-by-one` reports `index > len(x)` (or `len(x) < index`) as an `or` operand or the test of an `if` with no
  `else` whose body leaves (`return`, `raise`, `continue`, `break`), when `x[index]` is read in a later operand or later
  in the same block, and `index <= len(x)` (or `len(x) >= index`) in an `and` chain or `if` whose later operand or body
  reads `x[index]`: the value the check lets through, `index == len(x)`, raises `IndexError`. `x` is any expression
  (`self.items`). Not reported: insertion positions (`x.insert(index, v)`), another list, a function that also checks
  `index >= len(x)` or `index < len(x)`, a reassigned index, a branch that does not leave, and test files. Reject with
  `>=` and accept with `<`.
- `wall-clock-elapsed` reports a local assigned once from `time.time()`, `time.time_ns()`, `datetime.now()` or
  `datetime.utcnow()` whose every read is a subtraction from another wall-clock read, when the difference is compared or
  passed to a `record`, `observe`, `timing`, `histogram` or `distribution` call: the wall clock jumps with NTP
  corrections, so a timeout fires early or never and a duration turns negative. Not reported: a start that is also
  stored, sent or compared with a stored timestamp, a reassigned name, and test files. Read `time.monotonic()` or
  `time.perf_counter()` instead.
- `unchecked-request-conversion` reports `uuid.UUID(...)`, `int(...)`, `float(...)`, `Decimal(...)` and Django
  `UUIDField` lookups given untrusted request, route or response-header text outside a `try`/`except` for the
  conversion error (or typed route converter / serializer / pydantic model). Test files are skipped.
- Subprocess rules: `growing-process-arguments` (project-sized listings or joined paths passed as command arguments),
  `unguarded-option-list` (filtered/discovered list passed to a `--flag` without an emptiness guard),
  `jvm-heap-without-goal` (`java` started in a loop or pool with a heap ceiling and no heap goal),
  `status-only-spawn-check` (`Popen.poll()` or unwaited `proc.returncode` treated as success when `None`),
  `stderr-as-failure` (failing on non-empty `stderr` instead of `returncode != 0`), `head-cut-error-output`
  (truncating subprocess output to its front in an error or log), and `wrapper-only-timeout` (a timeout on a shell or
  launcher without killing its process group). Test and test-support files are skipped.
- Repeated-work rules: `constant-lookup-in-loop` (constant URL, registry, module, timezone or selector lookups inside
  a loop), `subtree-search-per-ancestor` (searching every ancestor's subtree while walking up parents without narrowing
  or caching), `repeated-call` (calling the same function to test its result and again to use it, or repeating the same
  unmemoized recursive call), `work-before-early-exit` (pure collection/sorting work computed right before an early
  exit that never reads it), and `read-all-before-pass` (reading every input file into one list before a single pass).
  Test files are skipped.
