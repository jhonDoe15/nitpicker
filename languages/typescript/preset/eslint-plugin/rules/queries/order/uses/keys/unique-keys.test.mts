import { typescriptRuleTester } from '../../../../../test-support/rule-tester.mts';
import { rule } from '../../no-unordered-query.mts';
import { importedQueries, on, query } from './test-support/one-row-queries.mts';

const IMPORTS = `import { alias, index, integer, pgTable, primaryKey, text, unique, uniqueIndex } from 'drizzle-orm/pg-core';
import { and, eq, inArray, isNotNull, isNull, not, or, sql } from 'drizzle-orm';`;
const TABLES = `${IMPORTS}
const teams = pgTable('teams', { id: text('id').primaryKey(), slug: text('slug').notNull().unique(), name: text('name') });
const invites = pgTable('invites', {
  key: integer('key').primaryKey(),
  code: text('code').notNull().unique('invites_code'),
  teamId: text('team_id').references(() => teams.id),
  slot: integer('slot'),
  email: text('email'),
}, (t) => [uniqueIndex('invites_team_slot').on(t.teamId, t.slot), index('invites_email').on(t.email)]);`;
const page = (form: string) => [{ messageId: 'page', data: { form } }];
const invite = (filter: string) => query(TABLES, on('invites', filter));
const many = (filter: string) => ({ code: invite(filter), errors: page('limit(1)') });

typescriptRuleTester().run('no-unordered-query: one row by a unique key', rule, {
  valid: [
    invite('eq(invites.code, id)'),
    invite('eq(id, invites.code)'),
    invite('eq(invites.key, n)'),
    invite('and(eq(invites.teamId, id), eq(invites.slot, n))'),
    invite('and(eq(invites.slot, n), isNull(invites.email), and(eq(invites.teamId, id)))'),
    invite('and(eq(invites.code, id), n ? eq(invites.email, n) : undefined)'),
    invite('inArray(invites.code, [id])'),
    invite('sql`${invites.code} = ${id}`'),
    invite('eq(invites.code, sql`lower(${id})`)'),
    invite('eq(invites.code, String(other.code))'),
    invite('sql`${invites.slot} between 1 and 3 and ${invites.code} = ${id}`'),
    invite("sql`${invites.email} = '(' and ${invites.code} = ${id}`"),
    invite('sql`${invites.code} = ${id} and (${invites.slot} > 1 and ${invites.slot} < 4)`'),
    invite('and(sql`${invites.teamId} = ${id} AND ${invites.slot} = 4`)'),
    query(TABLES, 'db.select().from(teams).where(eq(teams.slug, id)).limit(1).for("update")'),
  ],
  invalid: [
    many('eq(invites.teamId, id)'),
    many('eq(invites.email, id)'),
    many('eq(teams.slug, id)'),
    many("eq(invites.email, 'code')"),
    many('eq(invites.code, invites.email)'),
    many('or(eq(invites.code, id), eq(invites.slot, n))'),
    many('not(eq(invites.code, id))'),
    many('isNull(invites.code)'),
    many('isNotNull(invites.code)'),
    many('inArray(invites.code, [id, n])'),
    many('inArray(invites.code, [...id])'),
    many('inArray(invites.code, id)'),
    many('inArray(other, [id])'),
    many('eq(invites.code, sql`any(${id})`)'),
    many('eq(invites.code, sql<string>`SOME(${id})`)'),
    many('sql`${invites.code} = ${sql`any(${id})`}`'),
    many('eq(invites.code, any(id))'),
    many('eq(invites.code, sql`${invites.email}`)'),
    many('eq(invites.code, lower(invites.email))'),
    many("sql`not (${invites.slot} = 1 and ${invites.code} = ${id} and ${invites.email} = 'x')`"),
    many('sql`exists (select 1 from m where m.a = 1 and ${invites.code} = ${id} and m.b = 2)`'),
    many(
      "sql`(${invites.email} = 'x' and ${invites.code} = ${id} and ${invites.slot} = 1) is not true`",
    ),
    many('sql`case when ${n} and ${invites.code} = ${id} and ${n} then true end`'),
    {
      code: query(
        `${TABLES}\nconst codes = sql\`any(\${other})\`;`,
        on('invites', 'eq(invites.code, codes)'),
      ),
      errors: page('limit(1)'),
    },
    many('inArray(invites.code, [id, , n])'),
    many('isNull(other)'),
    many('sql`${invites.code} = ${invites.email}`'),
    many('sql`${invites.code} = ${id} or ${invites.slot} = 4`'),
    many('sql`${invites.code} in (${id}, ${n})`'),
    many('sql`${invites.code} <> ${id}`'),
    many('sql`${other.code} = ${id}`'),
    many('other`${invites.code} = ${id}`'),
    many('and(eq(invites.teamId, id), inArray(invites.slot, [1, 2]))'),
  ],
});

const KEPT = `${IMPORTS}
const versions = pgTable('versions', { id: text('id'), version: integer('version') },
  (t) => [primaryKey({ columns: [t.id, t.version] })]);
const imports = pgTable('imports', { id: text('id'), source: text('source').primaryKey() }, (t) => [index().on(t.id)]);
const notes = pgTable('notes', { id: idColumn(), slug: text('slug').unique() });
const files = pgTable('files', { id: text('id').unique(), path: text('path').primaryKey() });`;

typescriptRuleTester().run('no-unordered-query: an id that is or is not the key', rule, {
  valid: [
    query(KEPT, on('versions', 'and(eq(versions.id, id), eq(versions.version, n))')),
    query(KEPT, on('notes', 'eq(notes.id, id)')),
    query(KEPT, on('files', 'eq(files.id, id)')),
    query(KEPT, on('unknown', 'eq(unknown.id, id)')),
  ],
  invalid: [
    on('versions', 'eq(versions.id, id)'),
    on('imports', 'eq(imports.id, id)'),
    'db.select().from(notes).innerJoin(imports, eq(imports.id, notes.slug)).where(eq(notes.id, id)).limit(1)',
  ].map((body) => ({ code: query(KEPT, body), errors: page('limit(1)') })),
});

const columns = `{ key: integer('key'), team: text('team'), slot: integer('slot'), status: text('status'), deletedAt: text('deleted_at'), on: text('on') }`;
const table = (config: string, filter: string) =>
  query(`${IMPORTS}\nconst seats = pgTable('seats', ${columns}, ${config});`, on('seats', filter));
const PAIR = 'and(eq(seats.team, id), eq(seats.slot, n))';

typescriptRuleTester().run('no-unordered-query: the ways to declare a unique key', rule, {
  valid: [
    table('(t) => ({ pair: unique("pair").on(t.team, t.slot) })', PAIR),
    table('({ team, slot }) => [unique().on(team, slot)]', PAIR),
    table('(t) => { return [unique().on(t.team, t.slot).nullsNotDistinct()]; }', PAIR),
    table('(t) => [primaryKey({ columns: [t.team, t.slot] })]', PAIR),
    table('(t) => [primaryKey(t.team, t.slot)]', PAIR),
    table('(t) => ({ pk: primaryKey({ name: "pk", columns: [t.slot, t.team] }) })', PAIR),
    table(
      '(t) => [uniqueIndex().using("btree", t.team.asc().nullsLast().op("text_ops"), t.slot.desc())]',
      PAIR,
    ),
    query(
      `import { sqliteTable, text } from 'drizzle-orm/sqlite-core'; import { eq } from 'drizzle-orm';
const seats = sqliteTable('seats', { team_code: text().unique() });`,
      on('seats', 'eq(seats.team_code, id)'),
    ),
    query(
      `import { pgTableCreator } from 'drizzle-orm/pg-core'; import { eq } from 'drizzle-orm';
const table = pgTableCreator((name) => name); const seats = table('seats', (c) => ({ code: c.text().unique() }));`,
      on('seats', 'eq(seats.code, id)'),
    ),
    query(
      `${TABLES}\nconst own = alias(invites, 'own');`,
      on('own', 'and(eq(own.teamId, id), eq(own.slot, n))'),
    ),
  ],
  invalid: [
    '(t) => [index().on(t.team, t.slot)]',
    '(t) => [unique().on(t.team, t.slot, t.status)]',
    '(t) => [uniqueIndex().on(lower(t.team), t.slot)]',
    '(t) => [uniqueIndex().on(sql`lower(${t.team})`, t.slot)]',
    '(t) => [uniqueIndex()]',
    '(t) => [other]',
    '(t) => [primaryKey({ name: "pk" })]',
    'other',
    '(t) => { const keys = [unique().on(t.team, t.slot)]; return keys; }',
    '(t) => ({ ...other, slot: index().on(t.slot) })',
  ]
    .map((config) => ({ code: table(config, PAIR), errors: page('limit(1)') }))
    .concat([
      {
        code: query(`${TABLES}\nconst own = other(invites, 'own');`, on('own', 'eq(own.code, id)')),
        errors: page('limit(1)'),
      },
      {
        code: query(
          `${TABLES}\nlet own = pgTable('own', { code: text().unique() });`,
          on('own', 'eq(own.code, id)'),
        ),
        errors: page('limit(1)'),
      },
    ]),
});

const partial = (condition: string, filter: string) =>
  table(
    `(t) => [uniqueIndex().on(t.team).where(${condition})]`,
    `and(eq(seats.team, id), ${filter})`,
  );
const REST = 'eq(seats.slot, n)';

typescriptRuleTester().run('no-unordered-query: a unique index over some of the rows', rule, {
  valid: [
    partial('isNull(t.deletedAt)', 'isNull(seats.deletedAt)'),
    partial('sql`${t.deletedAt} IS NULL`', 'isNull(seats.deletedAt)'),
    partial('sql`deleted_at is null`', 'isNull(seats.deletedAt)'),
    partial('sql`("deleted_at" is null)`', 'sql`${seats.deletedAt} is null`'),
    partial('isNotNull(t.team)', REST),
    partial('sql`${t.team} is not null`', REST),
    partial('isNotNull(t.slot)', 'isNotNull(seats.slot)'),
    partial('isNotNull(t.status)', "inArray(seats.status, ['a', 'b'])"),
    partial("eq(t.status, 'active')", "eq(seats.status, 'active')"),
    partial("sql`${t.status} = 'active'`", "eq(seats.status, 'active')"),
    partial("sql`(status = 'active'::text)`", "eq(seats.status, 'active')"),
    partial("sql`${t.status} = ${'active'}`", "eq(seats.status, 'active')"),
    partial("sql`${t.status} in ('open', 'active')`", "eq(seats.status, 'active')"),
    partial("sql`${t.status} in ('open', 'active')`", "inArray(seats.status, ['active', 'open'])"),
    partial("inArray(t.status, ['open', 'active'])", "eq(seats.status, 'open')"),
    partial('sql`${t.on} = TRUE`', 'eq(seats.on, true)'),
    partial('sql`${t.on}`', 'eq(seats.on, true)'),
    partial('sql`${t.slot} = 1`', 'eq(seats.slot, 1)'),
    partial(
      "and(isNull(t.deletedAt), eq(t.status, 'active'))",
      "isNull(seats.deletedAt), eq(seats.status, 'active')",
    ),
    partial(
      "sql`${t.status} = 'active' AND ${t.deletedAt} IS NULL`",
      "isNull(seats.deletedAt), eq(seats.status, 'active')",
    ),
  ],
  invalid: (
    [
      ['isNull(t.deletedAt)', REST],
      ['isNull(t.deletedAt)', 'isNotNull(seats.deletedAt)'],
      ['isNull(t.deletedAt)', 'eq(seats.deletedAt, n)'],
      ['isNotNull(t.deletedAt)', 'isNull(seats.deletedAt)'],
      ["eq(t.status, 'active')", "eq(seats.status, 'open')"],
      ["eq(t.status, 'active')", 'eq(seats.status, n)'],
      ["eq(t.status, 'active')", 'isNotNull(seats.status)'],
      ["eq(t.status, 'active')", "inArray(seats.status, ['active', 'open'])"],
      ["eq(t.status, 'active')", "inArray(seats.status, ['active', n])"],
      ['eq(t.status, ACTIVE)', "eq(seats.status, 'active')"],
      ["sql`${t.status} like 'a%'`", "eq(seats.status, 'active')"],
      ["sql`${t.status} = 'active' or ${t.slot} = 1`", "eq(seats.status, 'active')"],
      ["sql`${t.status} in ('open', upper)`", "eq(seats.status, 'open')"],
      ['sql`${t.status} = ${t.slot}`', "eq(seats.status, 'open')"],
      ["sql`${t.status} = 'active' and ${t.slot} > 1`", "eq(seats.status, 'active')"],
      ["and(eq(t.status, 'active'), other(t.slot))", "eq(seats.status, 'active')"],
      ["or(eq(t.status, 'active'), isNull(t.slot))", "eq(seats.status, 'active')"],
    ] as const
  ).map(([condition, filter]) => ({
    code: partial(condition, filter),
    errors: page('limit(1)'),
  })),
});

const joined = (joins: string, filter: string) =>
  query(TABLES, `db.select().from(invites)${joins}.where(${filter}).limit(1)`);

typescriptRuleTester().run('no-unordered-query: one row through joins', rule, {
  valid: [
    joined('.innerJoin(teams, eq(teams.id, invites.teamId))', 'eq(invites.code, id)'),
    joined('.leftJoin(teams, eq(teams.slug, invites.email))', 'eq(invites.code, id)'),
    joined(
      '.innerJoin(teams, eq(teams.id, invites.teamId))',
      'and(eq(teams.slug, id), eq(invites.slot, n))',
    ).replace('eq(teams.id, invites.teamId)', 'eq(invites.teamId, teams.id)'),
    query(
      TABLES,
      'db.select().from(teams).innerJoin(invites, eq(invites.teamId, teams.id)).where(eq(invites.code, id)).limit(1)',
    ),
  ],
  invalid: [
    joined('.innerJoin(teams, eq(teams.name, invites.email))', 'eq(invites.code, id)'),
    joined('.innerJoin(teams, eq(teams.id, invites.teamId))', 'eq(teams.slug, id)'),
    joined('.leftJoin(teams, eq(teams.id, invites.teamId))', 'eq(teams.id, id)'),
    query(
      TABLES,
      'db.select().from(teams).leftJoin(invites, eq(invites.teamId, teams.id)).where(eq(invites.code, id)).limit(1)',
    ),
    query(
      TABLES,
      'db.select().from(teams).innerJoin(invites, eq(invites.teamId, teams.id)).where(eq(teams.slug, id)).limit(1)',
    ),
    query(TABLES, 'db.select().from(teams).crossJoin(invites).where(eq(teams.slug, id)).limit(1)'),
    ...['rightJoin', 'fullJoin'].map((join) =>
      query(
        TABLES,
        `db.select().from(teams).innerJoin(invites, and(eq(teams.id, id), eq(invites.code, n))).${join}(other, eq(other.id, id)).limit(1)`,
      ),
    ),
    query(
      "import { Kysely } from 'kysely';",
      'db.selectFrom("a").selectAll().innerJoin("b", "id", "a.b_id").where("a.id", "=", id).limit(1)',
    ),
  ].map((code) => ({ code, errors: page('limit(1)') })),
});

const HEAD = `import { and, eq, isNotNull } from 'drizzle-orm';
import * as schema from './schema';
import { invites, places, teams } from './schema';
import own from './tables';
import { missing } from './not-there';`;
typescriptRuleTester().run('no-unordered-query: a table of another file', rule, {
  valid: importedQueries(HEAD, [
    on('invites', 'eq(invites.code, id)'),
    on('invites', 'and(eq(invites.teamId, id), eq(invites.slot, n))'),
    on('schema.invites', 'eq(schema.invites.code, id)'),
    on('places', 'eq(places.place, id)'),
    on('teams', 'eq(teams.slug, id)'),
    on('own', 'eq(own.slug, id)'),
  ]),
  invalid: importedQueries(HEAD, [
    on('invites', 'eq(invites.email, id)'),
    on('invites', 'and(eq(invites.teamId, id), isNotNull(invites.slot))'),
    on('places', 'eq(places.room, id)'),
    on('missing', 'eq(missing.code, id)'),
  ]).map((form) => ({ ...form, errors: page('limit(1)') })),
});

const SLOTS = `${IMPORTS}
const invites = pgTable('invites', { code: text('code').primaryKey(), email: text('email') });
const slots = pgTable('slots', { org: text('org'), slug: text('slug'), gone: integer('gone') },
  (t) => [unique('one').on(t.org, t.slug, t.gone).nullsNotDistinct()]);
const spots = pgTable('spots', { org: text('org'), gone: integer('gone') }, (t) => [unique('one').on(t.org, t.gone)]);
const schema = { invites, places: slots, made: pgTable('made', { code: text('code').unique() }) } as const;
const more = { ...schema, invites, ...other };`;

typescriptRuleTester().run('no-unordered-query: null keys, larger limits, listed tables', rule, {
  valid: [
    on('slots', 'and(eq(slots.org, id), eq(slots.slug, n), isNull(slots.gone))'),
    on('slots', 'and(eq(slots.org, id), eq(slots.slug, n), eq(slots.gone, 1))'),
    'db.select().from(invites).where(eq(invites.code, id)).limit(2)',
    'db.select().from(invites).where(eq(invites.code, id)).limit(n)',
    'db.query.invites.findMany({ where: { id }, limit: 101 })',
    on('schema.invites', 'eq(schema.invites.code, id)'),
    on('schema.invites', 'eq(invites.code, id)'),
    on('schema.places', 'and(eq(slots.org, id), eq(slots.slug, n), isNull(slots.gone))'),
  ].map((body) => query(SLOTS, body)),
  invalid: [
    on('slots', 'and(eq(slots.org, id), isNull(slots.gone))'),
    'db.select().from(slots).where(and(eq(slots.org, id), eq(slots.slug, n))).limit(2)',
    on('slots', 'and(eq(slots.org, id), eq(slots.slug, n), isNotNull(slots.gone))'),
    on('spots', 'and(eq(spots.org, id), isNull(spots.gone))'),
    'db.select().from(invites).where(eq(invites.code, id)).limit(2).offset(1)',
    on('schema.invites', 'eq(schema.invites.email, id)'),
    on('schema.invites', 'eq(schema.places.code, id)'),
    on('schema.places', 'eq(schema.places.org, id)'),
    on('schema.made', 'eq(schema.made.code, id)'),
    on('schema.none', 'eq(schema.none.code, id)'),
    on('more.invites', 'eq(more.invites.code, id)'),
  ].map((body) => ({ code: query(SLOTS, body), errors: 1 })),
});

const LISTING = `import { eq } from 'drizzle-orm';
import { listing } from './listing';
import { invites } from './tables';`;

typescriptRuleTester().run('no-unordered-query: a table in an object of another file', rule, {
  valid: importedQueries(LISTING, [
    on('listing.invites', 'eq(listing.invites.code, id)'),
    on('listing.invites', 'eq(invites.code, id)'),
    on('listing.seats', 'eq(listing.seats.place, id)'),
    on('listing.teams', 'eq(listing.teams.slug, id)'),
  ]),
  invalid: importedQueries(LISTING, [
    on('listing.invites', 'eq(listing.invites.email, id)'),
    on('listing.seats', 'eq(listing.seats.room, id)'),
    on('listing.none', 'eq(listing.none.code, id)'),
  ]).map((form) => ({ ...form, errors: page('limit(1)') })),
});
