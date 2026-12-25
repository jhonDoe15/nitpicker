import { typescriptRuleTester } from '../../../../../test-support/rule-tester.mts';
import { rule } from '../../no-unordered-query.mts';
import { importedQueries, on, query } from './test-support/one-row-queries.mts';

const TABLES = `import { alias, integer, pgTable, text, uniqueIndex } from 'drizzle-orm/pg-core';
import { and, eq, inArray, isNotNull, isNull, ne, notInArray, or, sql } from 'drizzle-orm';
const invites = pgTable('invites', {
  key: integer('key').primaryKey(),
  code: text('code').notNull().unique(),
  teamId: text('team_id'),
  slot: integer('slot'),
  email: text('email'),
}, (t) => [uniqueIndex('invites_team_slot').on(t.teamId, t.slot)]);
const teams = pgTable('teams', { id: text('id').primaryKey(), name: text('name') });`;
const page = [{ messageId: 'page', data: { form: 'limit(1)' } }];
const helped = ([helper, filter]: readonly [string, string]) =>
  query(`${TABLES}\n${helper}`, on('invites', filter));
const joined = ([helper, filter]: readonly [string, string]) =>
  query(
    `${TABLES}\n${helper}`,
    `db.select().from(invites).innerJoin(teams, eq(teams.id, invites.teamId)).where(${filter}).limit(1)`,
  );
const SLOT =
  'const inSlot = (team, slot) => and(eq(invites.teamId, team), eq(invites.slot, slot));';
const BY_CODE = 'function byCode(code) { return eq(invites.code, code); }';
const COMPARE = 'const same = (column, value) => eq(column, value);';
const MANY_STEPS = 'function byCode(code) { log(code); return eq(invites.code, code); }';
const NESTED = `${BY_CODE}\nconst a1 = (v) => byCode(v);\nconst a2 = (v) => a1(v);\nconst a3 = (v) => a2(v);`;

typescriptRuleTester().run('no-unordered-query: a filter that a function returns', rule, {
  valid: [
    ...(
      [
        [SLOT, 'inSlot(id, n)'],
        [SLOT, 'and(inSlot(id, n), isNull(invites.email))'],
        [BY_CODE, 'byCode(id)'],
        [BY_CODE, 'byCode(String(other.code))'],
        [BY_CODE, 'byCode()'],
        [BY_CODE, 'byCode?.(id)'],
        [COMPARE, 'same(invites.code, id)'],
        [COMPARE, 'and(same(invites.teamId, id), same(invites.slot, n))'],
        ['const byCode = (table, code) => eq(table.code, code);', 'byCode(invites, id)'],
        ['const byCode = (table, code) => eq(table.code, code);', 'byCode(invites as any, id)'],
        ['const byCode = ({ code }) => eq(invites.code, code);', 'byCode({ code: id })'],
        [
          'const byCode = ({ code: text = "a" }) => eq(invites.code, text);',
          'byCode({ code: id })',
        ],
        ['const byCode = ({ code }) => eq(invites.code, code);', 'byCode(other)'],
        ['const byCode = ({ code }) => eq(invites.code, code);', 'byCode({ ...other, [n]: 1 })'],
        ['const byCode = (keys) => eq(invites.code, keys.code);', 'byCode({ code: id })'],
        ['const byCode = (keys) => eq(invites.code, keys.code);', 'byCode({ ...other })'],
        ['const byCode = (code = "a") => eq(invites.code, code);', 'byCode(id)'],
        ['const byCode = (...codes) => eq(invites.code, codes[0]);', 'byCode(id)'],
        ['const byCode = (code) => sql`${invites.code} = ${code}`;', 'byCode(id)'],
        [NESTED, 'a3(id)'],
      ] as const
    ).map(helped),
    joined([BY_CODE, 'byCode(id)']),
    joined([
      'const own = (code, team) => and(eq(invites.code, code), eq(teams.id, team));',
      'own(id, n)',
    ]),
    query(
      `${TABLES}\nconst own = (id) => ({ id });`,
      'db.query.invites.findMany({ where: own(id), limit: 1 })',
    ),
  ],
  invalid: [
    ...(
      [
        ['const team = (id) => eq(invites.teamId, id);', 'team(id)'],
        [
          'const any = (id, slot) => or(eq(invites.code, id), eq(invites.slot, slot));',
          'any(id, n)',
        ],
        ['const byCode = (table, code) => eq(table.code, code);', 'byCode(teams, id)'],
        ['const loop = (id) => and(loop(id), eq(invites.slot, id));', 'loop(id)'],
        ['const mine = (id) => [eq(invites.code, id)];', 'and(...mine(id))'],
        ['const byCode = "code";', 'byCode(id)'],
        ['let byCode = (code) => eq(invites.code, code);', 'byCode(id)'],
        ['const own = { code: (code) => eq(invites.code, code) };', 'own.code(id)'],
        [MANY_STEPS, 'byCode(id)'],
        ['function none() {}', 'none(id)'],
        [`${NESTED}\nconst a4 = (v) => a3(v);`, 'a4(id)'],
        [COMPARE, 'same(invites.code, invites.email)'],
        [COMPARE, 'same("code", id)'],
        [BY_CODE, 'byCode(invites.email)'],
        [BY_CODE, 'byCode([id, n])'],
        ['const byCode = (code = "a") => eq(invites.code, code);', 'byCode(invites.email)'],
        ['const byCode = ({ code }) => eq(invites.code, code);', 'byCode({ code: invites.email })'],
        [
          'const byCode = ({ code = 1 }) => eq(invites.code, code);',
          'byCode({ code: invites.email })',
        ],
        [
          'const byCode = (keys) => eq(invites.code, keys.code);',
          'byCode({ code: invites.email })',
        ],
        ['const byCode = (code) => sql`${invites.code} = ${code}`;', 'byCode(invites.email)'],
        ['const mine = (code) => eq(invites.slot, code);', 'mine({ code: id })'],
      ] as const
    ).map(helped),
    joined([BY_CODE, 'byCode(teams.name)']),
  ].map((code) => ({ code, errors: page })),
});

const partial = (condition: string, filter: string) =>
  query(
    `${TABLES}
const jobs = pgTable('jobs', { key: text('key'), kind: text('kind'), state: text('state') },
  (t) => [uniqueIndex('one_job').on(t.key).where(${condition})]);`,
    on('jobs', `and(eq(jobs.key, id), ${filter})`),
  );

typescriptRuleTester().run('no-unordered-query: a partial index that leaves values out', rule, {
  valid: [
    partial("sql`${t.kind} <> 'export'`", "eq(jobs.kind, 'delete')"),
    partial(
      "sql`${t.kind} != 'export' AND ${t.state} = 'on'`",
      "eq(jobs.kind, 'a'), eq(jobs.state, 'on')",
    ),
    partial("sql`${t.kind} NOT  IN ('a', 'b')`", "inArray(jobs.kind, ['c', 'd'])"),
    partial("ne(t.kind, 'export')", "eq(jobs.kind, 'delete')"),
    partial("ne(t.kind, 'export')", "ne(jobs.kind, 'export')"),
    partial("ne(t.kind, 'export')", "notInArray(jobs.kind, ['a', 'export'])"),
    partial("notInArray(t.kind, ['a', 'b'])", "eq(jobs.kind, 'c')"),
    partial('isNotNull(t.kind)', "ne(jobs.kind, 'a')"),
  ],
  invalid: [
    partial("sql`${t.kind} <> 'export'`", "eq(jobs.kind, 'export')"),
    partial("sql`${t.kind} <> 'export'`", 'eq(jobs.kind, n)'),
    partial("sql`${t.kind} <> 'export'`", 'isNotNull(jobs.kind)'),
    partial("sql`${t.kind} <> 'export'`", 'isNull(jobs.kind)'),
    partial('sql`${t.kind} not in ${n}`', "eq(jobs.kind, 'c')"),
    partial('sql`${t.kind} is null or 1`', 'isNull(jobs.kind)'),
    partial('sql`${t.kind} is null = true`', 'isNull(jobs.kind)'),
    partial("ne(t.kind, 'export')", "inArray(jobs.kind, ['a', 'export'])"),
    partial("ne(t.kind, 'export')", "ne(jobs.kind, 'delete')"),
    partial('ne(t.kind, n)', "eq(jobs.kind, 'c')"),
    partial("notInArray(t.kind, ['a', 'b'])", "ne(jobs.kind, 'a')"),
    partial("eq(t.kind, 'a')", "ne(jobs.kind, 'a')"),
    partial("eq(t.kind, 'a')", "ne(jobs.kind, 'b')"),
  ].map((code) => ({ code, errors: page })),
});

const HEAD = `import { and } from 'drizzle-orm';
import * as filters from './filters';
import byCode, { hidden, inviteSlot, openInvites, teamOf } from './filters';
import { invites, teams } from './schema';`;
typescriptRuleTester().run('no-unordered-query: a filter from another file', rule, {
  valid: importedQueries(HEAD, [
    on('invites', 'inviteSlot(id, n)'),
    on('invites', 'filters.inviteSlot(id, n)'),
    on('invites', 'byCode(id)'),
    on('teams', 'teamOf(teams, id)'),
  ]),
  invalid: importedQueries(HEAD, [
    on('invites', 'openInvites(id)'),
    on('invites', 'inviteSlot(id, invites.key)'),
    on('invites', 'teamOf(invites, id)'),
    on('invites', 'hidden(id)'),
  ]).map((form) => ({ ...form, errors: page })),
});
