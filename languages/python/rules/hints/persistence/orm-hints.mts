import {
  EAGER_RELATIONSHIP,
  MANY_TO_MANY_CASCADE_DELETE,
  MULTIPLE_COLLECTION_JOINS,
  UNINDEXED_FOREIGN_KEY,
  IN_MEMORY_QUERY,
} from '../../../catalog/rules/ids/data-rule-ids.mts';
import { RULES_TOOL } from '../../../catalog/rules/rules-tool.mts';
import { DJANGO_MODEL_HINTS } from '../django/django-model-hints.mts';
import { NARROW_HINTS, ROW_HINTS } from './row-hints.mts';
import { VERSION_HINTS } from './version-hints.mts';
import { DATABASE_ALIAS_HINTS } from '../django/database-hints.mts';
import { SIGNAL_HINTS } from '../django/signal-hints.mts';
import type { RuleHint } from '../hint-types.mts';

const QUERY_WORK: Readonly<Record<string, string>> = {
  count: 'counted or tested for none',
  filter: 'filtered',
  sort: 'sorted',
  aggregate: 'aggregated',
};

export const PERSISTENCE_HINTS: readonly RuleHint[] = [
  {
    tool: RULES_TOOL,
    rules: [EAGER_RELATIONSHIP],
    describe: (subject) => `\`${subject}\` loads its related rows on every query of the model`,
    allowed:
      'Leave `lazy` at its default (or set `lazy="raise"`) and load the relation on the queries that need it: `select(Order).options(selectinload(Order.lines))`. An exception fits only for a small lookup relation that every read of the model needs.',
  },
  {
    tool: RULES_TOOL,
    rules: [MANY_TO_MANY_CASCADE_DELETE],
    describe: (subject) =>
      `The many-to-many relationship \`${subject}\` deletes related rows that other owners still share`,
    allowed:
      'Cascade only `"save-update, merge"` on a `secondary=` (or `link_model=`) relationship; deleting the owner already deletes its rows in the association table.',
  },
  {
    tool: RULES_TOOL,
    rules: [MULTIPLE_COLLECTION_JOINS],
    describe: (subject: string): string => {
      const [first = '', second = ''] = subject.split(' ');
      return `\`${first}\` and \`${second}\` are both collections joined into one query, so it returns every row of the first once for each row of the second`;
    },
    allowed:
      'Load the collections with `selectinload`, one query each: `select(Order).options(selectinload(Order.lines), selectinload(Order.payments))`; one `joinedload` of a collection next to to-one relations stays one row per child. An exception fits only when both collections are known to stay small.',
  },
  {
    tool: RULES_TOOL,
    rules: [UNINDEXED_FOREIGN_KEY],
    describe: (subject) =>
      `The foreign key \`${subject}\` has no index that starts with it, so every delete of a referenced row and every lookup by it scans the table`,
    allowed:
      'Add `index=True` to the column (SQLAlchemy `mapped_column`/`Column`, SQLModel `Field`), an `Index` whose first column is it, or drop `db_index=False` (Django) or list the field first in `Meta.indexes`. Only MySQL indexes a foreign-key column by itself; PostgreSQL, SQL Server and SQLite do not. An exception fits only when the table is known to stay small.',
  },
  {
    tool: RULES_TOOL,
    rules: [IN_MEMORY_QUERY],
    describe: (subject: string): string => {
      const [model = '', shape] = subject.split(' ');
      const work = QUERY_WORK[shape ?? ''] ?? 'counted, filtered, sorted or aggregated';
      return `\`${model}\` rows are ${work} in Python after a query loaded them all, when the database could do it`;
    },
    allowed:
      'Ask the database: `.count()` or `.exists()` instead of `len()` or a truth test; `.filter()`/`.exclude()` (Django) or `.where()` (SQLAlchemy) instead of a comprehension, `filter()` or `next()`, and `.filter(...).exists()` instead of `any()` or `all()`; `.order_by()` instead of `sorted()`, `.sort()` or `max(key=)`; `.aggregate()`/`.annotate()` (Django) or `func.sum`/`func.count` with `group_by` (SQLAlchemy) instead of `sum()`, `max()`, `min()` or `Counter`. An exception fits only for a small fixed lookup table that is meant to be loaded whole.',
  },
  ...ROW_HINTS,
  ...NARROW_HINTS,
  ...VERSION_HINTS,
  ...DJANGO_MODEL_HINTS,
  ...SIGNAL_HINTS,
  ...DATABASE_ALIAS_HINTS,
];
