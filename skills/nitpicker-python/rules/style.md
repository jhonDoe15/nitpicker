# Types, names and style

Part of the [nitpicker-python](../SKILL.md) skill. Write these forms from the start; the gate is a backstop.

- Types: annotate every function, method and parameter; strict mypy, pyright or basedpyright (the project's own
  choice) checks the source roots. Fix the type. `# type: ignore`, `# noqa` and `# pyright: ignore`
  are findings themselves, so never write them, nor `# fmt: off`, `@no_type_check`, `if not TYPE_CHECKING:`
  around code, or a `.pyi` beside its `.py`. No `typing.cast` or explicit `Any`, in tests
  too: write the concrete type, `ParamSpec` for wrappers or `object`, narrow with `isinstance`, and
  parse untrusted input once in an adapter.
- Paths: `pathlib.Path` with `/`, `.read_text()`, `.exists()`. No `os.path`, no `open(path)`.
  A handle you keep open goes in a `with` block, never inline: not `json.load(open(path))` or
  `urlopen(url).read()` (`unclosed-inline-resource`).
- Strings: f-strings only. No `.format()` and no `%`.
- Defaults: `None`, then build the value inside the function. No mutable default arguments.
- Parameters: remove an unused one (`@override` marks an override; `_context` only when a callback
  signature fixes it). A `bool` that picks a behavior is keyword-only
  (`def send(message, *, urgent=False)`), two functions or an enum.
- Flow: no `else` after a `return`, and return an expression directly instead of assigning it to a
  local first. Build a list with a comprehension, not `append` in a loop.
- Boolean logic in its simplest exact form: `return a < b`, not an `if` that returns `True` and
  `False`; one `if a and b:`, not an `if` that only holds another `if`; `a != b`, not `not a == b`;
  `if ready:` first rather than `if not ready:` with an `else` (and `b if ready else a`); `not (a or b)`,
  not `not a and not b` (`simpler-boolean-logic`, ruff `SIM`).
- No method that only passes its parameters on to another method of the same class
  (`def total(self, items): return self._sum(items)`): call that method directly (or, when it is less visible, rename it to the alias's name and delete the alias).
- Imports: name what you use. No `from module import *`.
- Loops and calls: bind a new name rather than reassigning the loop variable; pass a function
  itself (`key=str`), not `lambda x: str(x)`; one `max(a, b, c)`, not nested calls.
- Records: `@dataclass(frozen=True)`, and `dataclasses.replace` for a changed copy. The project's
  validation library (pydantic by default) only in an `adapters/` package, where untrusted input is
  parsed once; pass frozen dataclasses on from there.
- A back reference in a record (a child's `parent`, an item's `order`) is
  `field(compare=False)` (`attrs.field(eq=False)`), or the generated `==` and `hash()` recurse
  until `RecursionError` (`generated-member-cycle`).
- Constants: a fixed set of strings is an `enum.StrEnum` (`class X(str, Enum)` before Python 3.11),
  not `STATUS_ACTIVE = "active"` constants or a class holding them. Settings like `DB_HOST` are fine.
- Names and comments: name files, packages and classes for their job (`price_rounding.py`), never
  `utils`, `helpers`, `common`, `misc`, `miscellaneous` or `*Manager`, also not before `mixin`,
  `module` or `base` (`HelperMixin`, `util_functions`); a role such as `SessionManager` is fine;
  pure logic shared between features goes in `shared/` under such a name. No commented-out code,
  and a `TODO` or `FIXME` carries an issue (`# TODO(#123): ...`, `# TODO PROJ-123: ...` or a link).
- Signatures: a value with three states is an enum, not `bool | None`; test `None` with
  `x if x is not None else default`, never `x or default`; return a new list or dict instead of
  changing an argument (`items.append`, also `message.content[0].pop(k)`; `copy.deepcopy` first for nested
  data). Hand a module-level dict, list or set to a class as a copy (`copy.deepcopy(DEFAULTS)`) and return a
  tuple, `frozenset` or `MappingProxyType` from a `@cache` function (`shared-state-mutation`). When code
  moves, change every caller and delete the old
  name: no alias (`Old = New`), module `__getattr__`, `@deprecated` or `DeprecationWarning` shim.
- A value put into an HTML string is escaped first, `f"<td>{html.escape(name)}</td>"`
  (`unescaped-html-value`).
- A replacement that comes from data goes to `re.sub` as a function, `re.sub(pattern, lambda _: value, text)`:
  a string template reads `\1` and `\g<name>` (`expanding-replacement`).
- A glob or pattern turned into a regex or `LIKE` pattern with `replace` calls is escaped for the target first
  (`re.escape(glob).replace("\\*", ".*")`), never rewritten from the raw value (`pattern-translation`).
- Arguments go in the order of the parameters: passing `docs` into the slot of `proc` when `docs` is another
  parameter of the callee is a swap (`swapped-arguments`); pass by keyword when the order is easy to mix up.
- A branch that handles `None` either leaves or is the whole story (`null-branch-fall-through`):
  `if value is None: out.append("null")` followed by `value.name` fails on the `None` path or handles the
  value twice. End the branch with `return` (or `raise`), or put the use in an `else`.
- A function does not call itself, directly or through another function of the module or class (`self-recursion`): a retry or poll is a `for attempt in range(attempts)` loop, a tree walk is a loop over a worklist that each step extends with the node's children, flat data is a comprehension. A recursion that counts its depth and stops at a fixed limit is fine (`depth + 1`, `if depth > MAX_DEPTH: return`). An exception fits only when the recursion is bounded and deliberate.
- Domain code (a `domain` directory) does not change what it was given (`mutating-method-in-domain`):
  `items.append(x)`, `items.sort()` or `table.update(other)` on a parameter. Build a new value with a
  comprehension or an unpacking (`[*items, x]`, `{**table, **other}`, `sorted(items)`), or copy the argument
  first (`items = list(items)`). A list or dict created and filled in the same function is fine.
- Parsed or posted input can hold a key with `null`: `body.get("alt", "")` and `"k" in body` then still give `None`
  (`null-valued-input-key`). Write `body.get("alt") or ""` for an empty default, or
  `v if (v := body.get("n")) is not None else 0` where `0` is valid, and test `body.get("k") is not None`.
- Request, session, cookie, token-header, remote-document and coordinator data can lack a key: read it with
  `.get(key)` and handle `None`, or test `key in data` first, never `request.session[KEY]` or
  `self.coordinator.data[device_id]` (`missing-key-subscript`).
- A generator, `map`, `filter` or `zip` result is read once: a second loop, `in` test or forwarded call sees
  nothing (`iterator-read-twice`). Materialize it first (`items = list(items)`); in a Django `save` override
  write `update_fields = kwargs["update_fields"] = list(update_fields)` before testing it.
- Hand every parameter on: an override passes what the base method declares
  (`super().parse(result, partial=partial)`), a wrapper passes the keyword its callee shares, and
  `serialize()` returns every `__init__` argument (`parameter-not-forwarded`).
- Handle an empty id list or an unsaved row before the query: `queryset.none()` or `pk__in=ids`, never an empty `Q()` branch, `reduce(or_, ..., Q())` or a `Q()` filled in a loop with no emptiness check, since a filter without conditions matches every row (`empty-filter-condition`).
- Django `get`, `get_or_create` and `update_or_create` look up by the primary key, a unique field or every field of a unique constraint, never by a name or an `|` of `Q` objects; use `filter(...).first()` when several rows are possible and put JSON, array and text fields in `defaults={...}` (`non-unique-lookup`).
- Django values that can be `None` (a `null=True` field, `.first()`, `.last()`, `cleaned_data.get(...)`, `request.user` attributes) are checked before use: `if x is None: return`, `x or default`, `getattr(x, "a", None)` or `filter(field__isnull=False)` (`nullable-dereference`). A Django project configures `django-stubs` (mypy plugin) or `django-types` (pyright) so these values are Optional (`django-types-missing`).
- Django query settings name real things: `search_fields`, `ordering`, `list_filter` and `filterset_fields` entries are fields or `__` paths that end at a column (`["app__name"]`, not the relation `"app"`), and a `ModelChoiceFilter` gets the queryset of the model its relation points to, with a `to_field_name` that exists (`unresolved-query-field`, `filter-model-mismatch`).
- DRF serializer fields say what the model allows: `allow_null=True` over a `null=True` column or a reverse one-to-one relation (also for a nested `read_only` serializer), `required=False` over a blank or default column, and a method field that can return `None` has an `Optional` annotation or `@extend_schema_field(..., allow_null=True)` (`serializer-null-mismatch`).
- A serializer `Meta.fields` list keeps the fields most other serializers of the model expose, or the serializer is named as a variant (`BriefDeviceSerializer`, `NestedDeviceSerializer`) (`serializer-fields-omitted`).
- A django-tables2 column over a value that is not a database field (a property, a `GenericForeignKey`, a related manager) says how it sorts: `orderable=False`, `order_by=(...)` with real fields or an `order_<name>` method (`unsortable-table-column`).
- Methods that return a new value (`str.strip`, `datetime.replace`, `Path.with_suffix`, a queryset `filter`)
  must have their result assigned or returned (`query = query.filter(...)`); `qs.delete()` and
  `get_or_create()` return a tuple that is always true, so unpack it before testing (`discarded-new-value`).
- Return the result of a helper that builds the function's own result
  (`return self.async_update_and_abort(...)`, `return self.executor.stage_ok()`); as the last statement of the
  function or of a branch it is dropped and the function goes on or ends without a result
  (`unreturned-result`).
- Regexes: an argument built into a `re` pattern goes through `re.escape(value)`; plain text is
  compared with `in`, `startswith` or `==` (`regex-unescaped-value`).
  Every part of a literal pattern must change what it matches (`a|b|a`, `[_a-z_]` and `x{1}` are
  `regex-part-defect`), and nested quantifiers such as `^( *[a-z]+)*$` are `regex-backtracking`.
- Pick the cheaper collection form: a `set()` for items you test with `in` while you collect them
  (`list-used-as-set`), a `dict` built once before a loop instead of `next(x for x in xs if x.key == key)`
  in it (`linear-lookup-in-loop`), and `min`/`max` instead of `sorted(xs)[0]` (ruff `FURB192`).
- Rows from `.iterator()`, `yield_per`, `stream_results` or a server-side cursor are handled as they
  arrive, flushing a fixed-size batch inside the loop, never appended to one list of every row
  (`streamed-rows-collected`).
- HTTP text: lowercase (`lower()` or `casefold()`) a header value, host, cookie name or file extension before
  comparing it, and parse `Accept*`, `Content-Type`, `Cache-Control`, `If-None-Match` and `Cookie` with
  `email.message`, `werkzeug.http` or `http.cookies.SimpleCookie` instead of `split(",")` or `split(";")`
  (`http-value-case`, `hand-split-http-header`). The request header mapping ignores the case of a name; a
  library that is itself the parser takes an exception.
- Check a response (`raise_for_status()`, `status_code`, `ok`) before `.json()` reads it, or read `.text` and parse it in
  `try`: an error page from a proxy is HTML and the `ValueError` hides the status (`unchecked-response-json`).
- A parsed float is checked with `math.isfinite(x)`, not only `math.isnan(x)`: `float("inf")` passes `isnan`
  (`nan-only-guard`).
- A bounds check before a read rejects with `index >= len(items)` (or accepts with `index < len(items)`): `index > len(items)`
  lets `index == len(items)` through to an `IndexError` (`index-bound-off-by-one`); `>` is right only for an insertion
  position.
- A duration or a timeout is measured with a monotonic clock, not two wall-clock reads (`wall-clock-elapsed`):
  read `time.monotonic()` for both ends of a duration or a timeout; keep `time.time()` for stored timestamps.
- Split `key:value` text once (`text.partition(":")` or `text.split(":", 1)`), not with `text.split(":")[1]`,
  which drops what follows the second separator (`pair-split-drops-rest`).
- Key a dict or set by a tuple (`(tenant, name)`) or a `NamedTuple`, not by `f"{tenant}:{name}"`, which collides when a
  part holds the delimiter (`delimited-lookup-key`).
- Split a host and port with `urllib.parse.urlsplit("//" + host)` (`.hostname` and `.port`) or `ipaddress`, not with
  `host.split(":")`, which breaks IPv6 literals such as `[::1]:3000` (`host-port-colon-split`).
- Paths, routes and hosts are matched by whole segments (`prefix-without-boundary`): `x == base or
x.startswith(base + "/")`, `host == domain or host.endswith("." + domain)`. Remove a suffix or prefix with
  `removesuffix` and `removeprefix`, not `name.replace(".git", "")` (`unanchored-affix-replace`).
- A lookup key and its collection are normalized the same way (`case-mismatched-lookup`): build the set with
  `{v.lower() for v in values}` when the key is `x.lower()`.
- A precondition message names the checked value (`precondition-message-names-other-value`).
- Query text built from parts is well formed once joined (`malformed-query-text`): a placeholder after each
  operator, one value per `INSERT` column, a leading space on each appended fragment.
- A listing follows its page marker (`unpaged-listing`): `get_paginator("list_objects_v2")`, or a loop on
  `NextContinuationToken`; RediSearch `Query(...).paging(offset, count)` in a loop.
- Call the base member when you override one that carries state: `super().available and ...`,
  `super().save(*args, **kwargs)`, `super().setUp()`; the overrides of a member in the project, and the known
  contracts of Home Assistant, Django and test cases, build on it (`override-without-super`).
- Keep a sync function and its async twin (`batch_iterate`/`abatch_iterate`, `_stream`/`_astream`) in step:
  the same parameters, early returns, caught exception types and calls, or one shared implementation both call
  (`async-twin-drift`).
