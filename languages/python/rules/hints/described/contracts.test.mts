import { describe, expect, it } from 'vitest';
import { describeRuleFinding, withHint } from '../../rule-hints.mts';
import { allowedForm } from './test-support/allowed-form.mts';

const handler = (site: string) =>
  `Take and return a separate schema (a Pydantic model or a frozen dataclass) in the ${site} of route handler \`show\` and map \`<Entity>\` to it in the service: \`<Entity>\` is a ORM entity, so the response serializes every column and loaded relation and ties the API to the database schema`;
const releases =
  '`gather over releases` rejects at the first failure and leaves the other releases unobserved, so their errors are lost';

describe('contract, batch and lifecycle descriptions', () => {
  it.each([
    [
      'contract-infrastructure-type',
      'load',
      'Take a repository or a port (a `Protocol` the feature defines) and return frozen dataclasses or domain types from `load`: `<type>` is a persistence handle, so every importer of this feature depends on its database session',
    ],
    [
      'contract-infrastructure-type',
      'load|web|Request',
      'Take plain values and return a frozen dataclass or a domain type from `load`, and read the request in the route handler or view: `Request` is a web request or response object, so every importer of this feature needs a live HTTP exchange',
    ],
    ['handler-entity-type', 'show', handler('return type')],
    ['handler-entity-type', 'show|response_model=', handler('`response_model=`')],
    ['handler-entity-type', 'show|parameter body', handler('parameter `body`')],
    [
      'dataloader-batch-result',
      'load|lookup|rows[key]',
      'The batch function `load` reads `rows[key]` for every key: a key with no row raises, which fails the whole batch and every caller waiting on it',
    ],
    [
      'dataloader-batch-result',
      'load|empty',
      'The batch function `load` returns an empty list: a DataLoader needs exactly one entry per key, so callers get nothing (or the batch fails) when no row matched',
    ],
    [
      'dataloader-batch-result',
      'load|unmapped|dict',
      'The batch function `load` returns a dict instead of one entry per key in the order of the keys: values reach the wrong callers and a missing row shifts every entry after it',
    ],
    [
      'dataloader-batch-result',
      'load',
      'The batch function `load` returns rows as they come instead of one entry per key in the order of the keys: values reach the wrong callers and a missing row shifts every entry after it',
    ],
    ['cleanup-skipped-on-failure', 'gather over releases', releases],
    [
      'cleanup-skipped-on-failure',
      'close()',
      '`close()`: when the first release raises, the later steps never run, so a connection stays open and the state is not reset',
    ],
    [
      'cached-rejection',
      'functools cache on load',
      '`functools cache on load`: the cache stores the coroutine object, so the second call awaits an already awaited coroutine and raises',
    ],
    [
      'cached-rejection',
      'self._task',
      '`self._task`: a cached task or future keeps its failure, so every later call replays it instead of trying again',
    ],
  ])('describe %s for %s', (rule, subject, description) => {
    expect(describeRuleFinding(rule, subject)).toBe(description);
  });

  it('closes a connection opened inline with contextlib.closing', () => {
    expect(allowedForm('unclosed-inline-resource', 'connect()')).toBe(
      'Close the connection with `with contextlib.closing(sqlite3.connect(path)) as connection:`; `with sqlite3.connect(path)` alone only commits or rolls back and leaves the connection open.',
    );
  });

  it('uses the format placeholders when no database library is known', () => {
    expect(allowedForm('sql-string-formatting', 'cursor.execute', {})).toBe(
      'Pass the values as query parameters: `cursor.execute("SELECT * FROM users WHERE id = %s", (user_id,))`, `session.execute(text("SELECT * FROM users WHERE id = :id"), {"id": user_id})` in SQLAlchemy, `Model.objects.raw("... WHERE id = %s", [user_id])` in Django. Build placeholder lists from placeholders alone (`", ".join(["%s"] * len(ids))`) and optional filters as `conditions.append("name = %s")` joined with `" AND "`. A table or column name comes from a fixed lookup (`COLUMNS[key]` over a dict of constant names), a check against a constant set that stops otherwise (`if column not in ALLOWED: raise ValueError(column)`), a `Literal[...]` or `Enum` value, the schema (`table.name`, `model._meta.db_table`), or a quoting call (`psycopg.sql.Identifier(name)`, `dialect.identifier_preparer.quote(name)`).',
    );
  });

  it('advises the standard logger when the project names none', () => {
    const finding = {
      tool: 'ruff',
      rule: 'G004',
      path: 'src/a.py',
      identity: 'x',
      message: 'Found.',
      classification: 'enforceable',
    };

    expect(withHint(finding, {})['allowedForm']).toBe(
      'Pass the values as arguments, not a formatted string: `logger.info("Loaded %s items", count)`.',
    );
  });
});
