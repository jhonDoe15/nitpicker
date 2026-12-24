import { afterAll } from 'vitest';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { typedCases } from '../../../test-support/typed-cases.mts';
import { rule } from './no-unbounded-query-array.mts';

const tester = typescriptRuleTester();
const inList = (name: string) => [{ messageId: 'inList', data: { name } }];
const insertRows = (name: string) => [{ messageId: 'insertRows', data: { name } }];
const KYSELY = 'import { Kysely, sql } from "kysely";';
const KNEX = 'import knex from "knex";';
const DRIZZLE = 'import { inArray } from "drizzle-orm";';
const TYPEORM = 'import { In, Repository } from "typeorm";';

tester.run('no-unbounded-query-array', rule, {
  valid: [
    `${KYSELY} export async function f(db, ids) { if (ids.length === 0) { return []; } return db.selectFrom("a").selectAll().where("id", "in", ids.map(String)).execute(); }`,
    `${KYSELY} export async function f(db, ids) { if (ids.length === 0) { return []; } return db.selectFrom("a").selectAll().where("id", "in", [...ids]).execute(); }`,
    `${KYSELY} export async function f(db, rows) { if (rows.length === 0) { return; } await db.insertInto("a").values(rows.map((r) => ({ a: r.a }))).execute(); }`,
    `${KYSELY} export async function f(db, ids) { const s = new Set(ids); if (s.size === 0) { return []; } return db.selectFrom("a").selectAll().where("id", "in", [...s]).execute(); }`,
    `${KYSELY} export async function f(db, ids) { if (isEmpty(ids)) { return []; } return db.selectFrom("a").selectAll().where("id", "in", ids).execute(); }`,
    `${TYPEORM} export const f = (cache, x) => cache.insert(x.map((a) => a));`,
    `${KYSELY} export async function f(db, ids) { if (ids.length === 0) { return []; } return db.selectFrom("asset").selectAll().where("id", "in", ids).execute(); }`,
    `${KYSELY} export const f = (db, ids) => ids.length > 0 ? db.selectFrom("asset").selectAll().where("id", "in", ids).execute() : [];`,
    `${KYSELY} export const f = (db) => db.selectFrom("asset").selectAll().where("status", "in", ["a", "b"]).execute();`,
    `${KYSELY} export const f = (db, ids) => db.selectFrom("asset").selectAll().where("id", "=", sql\`any(\${ids}::uuid[])\`).execute();`,
    `${KYSELY} export const f = (db) => db.selectFrom("asset").selectAll().where("id", "in", db.selectFrom("album").select("assetId")).execute();`,
    `${KYSELY} export const f = (db) => db.selectFrom("asset").selectAll().where("id", "in", (eb) => eb.selectFrom("album").select("assetId")).execute();`,
    `${KYSELY} export async function f(db, ids) { for (const part of chunk(ids, 1000)) { await db.deleteFrom("asset").where("id", "in", part).execute(); } }`,
    `${KYSELY} export const f = (db, ids) => chunked(ids, (part) => db.deleteFrom("asset").where("id", "in", part).execute());`,
    `${KYSELY} export class Repo { @Chunked() async remove(ids) { await this.db.deleteFrom("asset").where("id", "in", ids).execute(); } }`,
    `${KYSELY} export class Repo { @Batch.chunked() async remove(ids) { await this.db.deleteFrom("asset").where("id", "in", ids).execute(); } }`,
    `${KYSELY} export async function f(db, ids) { if (ids.length === 0) { return; } await db.deleteFrom("a").where("id", "in", Array.from(new Set(ids))).execute(); }`,
    `${KYSELY} const STATUSES = ["a", "b"]; export const f = (db) => db.deleteFrom("a").where("s", "in", Array.from(STATUSES)).execute();`,
    `${KYSELY} export const f = (db) => db.insertInto("a").values(Array.from({ length: 3 }, () => ({ b: 1 }))).execute();`,
    `${KYSELY} export async function f(db, items) { if (items.length === 0) { return; } const ids = items.map((item) => item.id); await db.deleteFrom("asset").where("id", "in", ids).execute(); }`,
    `${KYSELY} export const f = (db, row) => db.insertInto("asset").values(row).execute();`,
    `${KYSELY} export const f = (db, rows) => db.insertInto("asset").values(rows.slice(0, 100)).execute();`,
    `${KYSELY} export async function f(db, rows) { if (!rows.length) { return; } await db.insertInto("asset").values(rows).execute(); }`,
    `${KNEX} export async function f(db, ids) { if (ids.length === 0) { return []; } return db("users").whereIn("id", ids); }`,
    `${KNEX} export const f = (db, rows) => db.batchInsert("users", rows, 500);`,
    'export const f = (list, ids) => list.where("id", "in", ids);',
    `${TYPEORM} export const f = (repo) => repo.findBy({ status: In(["a", "b"]) });`,
    `${DRIZZLE} export async function f(db, users, ids) { if (ids.length === 0) { return []; } return db.select().from(users).where(inArray(users.id, ids)); }`,
  ],
  invalid: [
    {
      code: `${KYSELY} export const f = (db, ids) => db.selectFrom("asset").selectAll().where("id", "in", ids).execute();`,
      errors: inList('ids'),
    },
    {
      code: `${KYSELY} export const f = (db, dto) => db.deleteFrom("asset").where("ownerId", "not in", dto.ownerIds).execute();`,
      errors: inList('dto.ownerIds'),
    },
    {
      code: `${KYSELY} export const f = (db, ids) => db.selectFrom("asset").selectAll().where((eb) => eb("id", "in", ids)).execute();`,
      errors: inList('ids'),
    },
    {
      code: `${KYSELY} export const f = (db, rows) => db.insertInto("a").values(Array.from(rows)).execute();`,
      errors: insertRows('Array.from(rows)'),
    },
    {
      code: `${KYSELY} export class Repo { @Traced async remove(ids) { await this.db.deleteFrom("asset").where("id", "in", ids).execute(); } }`,
      errors: inList('ids'),
    },
    {
      code: `${KYSELY} export class Repo { @Batch.traced() async remove(ids) { await this.db.deleteFrom("asset").where("id", "in", ids).execute(); } }`,
      errors: inList('ids'),
    },
    {
      code: `${KYSELY} export class Repo { @(traced()()) async remove(ids) { await this.db.deleteFrom("asset").where("id", "in", ids).execute(); } }`,
      errors: inList('ids'),
    },
    {
      code: `${KYSELY} export const f = (db, items) => db.insertInto("asset").values(items.map((item) => ({ id: item.id }))).execute();`,
      errors: insertRows('this array'),
    },
    {
      code: `${KYSELY} export const f = (db, rows: Row[]) => db.insertInto("asset").values(rows).execute();`,
      errors: insertRows('rows'),
    },
    {
      code: `${KNEX} export const f = (db, ids) => db("users").whereIn("id", ids);`,
      errors: inList('ids'),
    },
    {
      code: `${KNEX} export const f = (db, users) => db("users").insert(users.map((user) => user.row));`,
      errors: insertRows('users.map((user) => user.row)'),
    },
    {
      code: `${TYPEORM} export const f = (repo, ids) => repo.findBy({ id: In(ids) });`,
      errors: inList('ids'),
    },
    {
      code: `${TYPEORM} export const f = (repo, rows: Row[]) => repo.insert(rows);`,
      errors: insertRows('rows'),
    },
    {
      code: `${DRIZZLE} export const f = (db, users, ids) => db.select().from(users).where(inArray(users.id, ids));`,
      errors: inList('ids'),
    },
    {
      code: `${DRIZZLE} export const f = (db, users, rows: NewUser[]) => db.insert(users).values(rows);`,
      errors: insertRows('rows'),
    },
  ],
});

const inAssets = (args: string, list: string) =>
  `${KYSELY} export const f = (${args}) => db.selectFrom("asset").selectAll().where("id", "in", ${list}).execute();`;
const inserted = (args: string, rows: string) =>
  `${KYSELY} export const f = (${args}) => db.insertInto("asset").values(${rows}).execute();`;

tester.run('no-unbounded-query-array shapes of the array and its guards', rule, {
  valid: [
    inserted('db, rows: Row', 'rows'),
    inserted('db, { rows }', 'rows'),
    inserted('db, items', 'await items'),
    inserted('db', '[{ a: 1 }]'),
    inserted('db, x', 'x'),
    inserted('db', 'missing'),
    inserted('db, rows', 'Array.from({ length: Math.ceil(rows.length / 100) })'),
    inAssets(
      'db, rows',
      'Array.from({ length: Math.min(rows.length, 100) }, (_, i) => rows[i].id)',
    ),
    inserted('db', '[one, two]'),
    inserted('db', '[, one]'),
    `${KYSELY} export const f = (db, ids) => db.whereIn("id", ids);`,
    `${KYSELY} export const f = (db, id, field) => db.selectFrom("a").selectAll().where("id", field, id).execute();`,
    `${KYSELY} export const f = (db, map) => { const rows = Object.values(map).slice(0, 1); return db.insertInto("a").values(rows).execute(); };`,
    `${KYSELY} export async function f(db, groups) { for (const ids of chunk(groups)) { await db.deleteFrom("a").where("id", "in", ids).execute(); } }`,
    `${KYSELY} export const f = (db, ids) => chunk(ids, 100).map((part) => db.deleteFrom("a").where("id", "in", part).execute());`,
    `${KYSELY} export const f = (db, ids) => { const parts = chunk(ids, 100); return parts.map((part) => db.deleteFrom("a").where("id", "in", part).execute()); };`,
  ],
  invalid: [
    { code: inserted('db, rows: readonly Row[]', 'rows'), errors: insertRows('rows') },
    { code: inserted('db, rows: Array<Row>', 'rows'), errors: insertRows('rows') },
    { code: inserted('db, rows', '[...rows]'), errors: insertRows('[...rows]') },
    { code: inAssets('db, ids', '[...new Set(ids)]'), errors: inList('[...new Set(ids)]') },
    {
      code: `${KYSELY} export const f = (db, ids) => wrap()(() => db.deleteFrom("a").where("id", "in", ids).execute());`,
      errors: inList('ids'),
    },
    {
      code: `${KYSELY} export class Repo { @(tags[0])() async remove(ids) { await this.db.deleteFrom("a").where("id", "in", ids).execute(); } }`,
      errors: inList('ids'),
    },
    {
      code: 'import { inArray } from "drizzle-orm/pg-core"; export const f = (db, t, ids) => db.select().from(t).where(inArray(t.id, ids));',
      errors: inList('ids'),
    },
    {
      code: `export const f = (db, ids) => db("users").whereIn("id", ids);\n${KNEX}`,
      errors: inList('ids'),
    },
    {
      code: `${TYPEORM} export const f = (repo, ids) => repo.createQueryBuilder("u").whereInIds(ids).getMany();`,
      errors: inList('ids'),
    },
    {
      code: `${TYPEORM} export const f = (self, rows: Row[]) => self.userRepository.insert(rows);`,
      errors: insertRows('rows'),
    },
  ],
});

const { tester: typedTester, typed, cleanup } = typedCases('nitpicker-unbounded-array-');
afterAll(cleanup);

typedTester.run('no-unbounded-query-array tuples and unions by type', rule, {
  valid: [
    typed(inserted('db: any, pair: [string, string]', 'pair')),
    typed(inserted('db: any, row: { a: number }', 'row')),
  ],
  invalid: [
    {
      ...typed(inserted('db: any, rows: string[] | undefined', 'rows')),
      errors: insertRows('rows'),
    },
  ],
});
