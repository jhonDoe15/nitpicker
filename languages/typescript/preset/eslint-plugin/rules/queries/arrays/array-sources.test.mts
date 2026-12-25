import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-unbounded-query-array.mts';

const DRIZZLE =
  "import { eq, inArray } from 'drizzle-orm';\nimport { customers, db, orders } from './db.ts';";
const KYSELY = "import { Kysely } from 'kysely';\nimport { z } from 'zod';";
const PG = "import { Pool } from 'pg';\nconst pool = new Pool();";
const SQLITE = "import Database from 'better-sqlite3';\nconst db = new Database('app.db');";
const TYPEORM = "import type { Repository } from 'typeorm';";
const inList = (name: string) => [{ messageId: 'inList', data: { name } }];

typescriptRuleTester().run('no-unbounded-query-array by where the array comes from', rule, {
  valid: [
    {
      name: 'ids of a query with a limit',
      code: `${DRIZZLE}
export async function recent() {
  const rows = await db.select().from(orders).orderBy(orders.id).limit(100);
  const ids = rows.map((order) => order.customerId);
  return db.select().from(customers).where(inArray(customers.id, ids));
}`,
    },
    {
      name: 'different ids of a query with a limit',
      code: `${DRIZZLE}
export async function recent() {
  const rows = await db.query.orders.findMany({ limit: 100, orderBy: orders.id });
  return db.select().from(customers).where(inArray(customers.id, [...new Set(rows.map((order) => order.customerId))]));
}`,
    },
    {
      name: 'a request field with a maximum length',
      code: `${KYSELY}
const Body = z.object({ ids: z.array(z.string()).max(100) });
export async function lookup(db: Kysely<Tables>, body: unknown) {
  const { ids } = Body.parse(body);
  return db.selectFrom('customer').selectAll().where('id', 'in', ids).execute();
}`,
    },
    {
      name: 'a function of the file that only gets chunks',
      code: `${KYSELY}
import { chunk } from 'lodash';
async function removePart(db: Kysely<Tables>, part: string[]) {
  await db.deleteFrom('customer').where('id', 'in', part).execute();
}
export async function remove(db: Kysely<Tables>, ids: string[]) {
  for (const part of chunk(ids, 500)) await removePart(db, part);
}`,
    },
    {
      name: 'the whole list as one parameter',
      code: `${PG}
export const load = (ids: string[]) => pool.query('SELECT id FROM users WHERE id = ANY($1)', [ids]);`,
    },
    {
      name: 'placeholders for a fixed list',
      code: `${PG}
const CLOSED = ['done', 'cancelled'];
export const load = () =>
  pool.query(
    \`SELECT id FROM orders WHERE state IN (\${CLOSED.map((_, index) => \`$\${index + 1}\`).join(', ')})\`,
    CLOSED,
  );`,
    },
    {
      name: 'placeholders for the columns of one row',
      code: `${SQLITE}
export function insert(row: Record<string, string>) {
  const columns = Object.keys(row);
  const places = columns.map(() => '?').join(', ');
  db.prepare(\`INSERT INTO users (\${columns.join(', ')}) VALUES (\${places})\`).run(...Object.values(row));
}`,
    },
    {
      name: 'placeholders for a slice',
      code: `${SQLITE}
export function load(ids: string[]) {
  const part = ids.slice(0, 500);
  const places = part.map(() => '?').join(', ');
  return db.prepare(\`SELECT id FROM users WHERE id IN (\${places})\`).all(...part);
}`,
    },
    {
      name: 'a TypeORM list that is a chunk',
      code: `${TYPEORM}
export const load = (users: Repository<User>, ids: string[]) =>
  users.createQueryBuilder('user').where('user.id IN (:...ids)', { ids: ids.slice(0, 500) }).getMany();`,
    },
    {
      name: 'a TypeORM list that is fixed',
      code: `${TYPEORM}
export const load = (users: Repository<User>) =>
  users.createQueryBuilder('user').where('user.state IN (:...states)', { states: ['new', 'open'] }).getMany();`,
    },
  ],
  invalid: [
    {
      name: 'ids of a query without a limit',
      code: `${DRIZZLE}
export async function open() {
  const rows = await db.select().from(orders).where(eq(orders.state, 'open'));
  const ids = rows.map((order) => order.customerId);
  return db.select().from(customers).where(inArray(customers.id, ids));
}`,
      errors: inList('ids'),
    },
    {
      name: 'a request field without a maximum length',
      code: `${KYSELY}
const Body = z.object({ ids: z.array(z.string()) });
export async function lookup(db: Kysely<Tables>, body: unknown) {
  const { ids } = Body.parse(body);
  return db.selectFrom('customer').selectAll().where('id', 'in', ids).execute();
}`,
      errors: inList('ids'),
    },
    {
      name: 'a function of the file that gets a chunk and a whole list',
      code: `${KYSELY}
import { chunk } from 'lodash';
async function removePart(db: Kysely<Tables>, part: string[]) {
  await db.deleteFrom('customer').where('id', 'in', part).execute();
}
export async function remove(db: Kysely<Tables>, ids: string[], more: string[]) {
  for (const part of chunk(ids, 500)) await removePart(db, part);
  await removePart(db, more);
}`,
      errors: inList('part'),
    },
    {
      name: 'numbered placeholders',
      code: `${PG}
export async function load(ids: string[]) {
  const places = ids.map((_, index) => \`$\${index + 1}\`).join(', ');
  return pool.query(\`SELECT id FROM users WHERE id IN (\${places})\`, ids);
}`,
      errors: inList('ids'),
    },
    {
      name: 'question marks written in the query',
      code: `${SQLITE}
export const remove = (keys: string[]) =>
  db.prepare(\`DELETE FROM entry WHERE key IN (\${keys.map(() => '?').join(', ')})\`).run(...keys);`,
      errors: inList('keys'),
    },
    {
      name: 'a TypeORM list',
      code: `${TYPEORM}
export const load = (users: Repository<User>, ids: string[]) =>
  users.createQueryBuilder('user').where('user.id IN (:...ids)', { ids }).getMany();`,
      errors: inList('ids'),
    },
    {
      name: 'a second TypeORM condition',
      code: `${TYPEORM}
export const load = (users: Repository<User>, team: string, input: Input) =>
  users
    .createQueryBuilder('user')
    .where('user.team = :team', { team })
    .andWhere('user.id IN (:...ids)', { ids: input.ids })
    .getMany();`,
      errors: inList('input.ids'),
    },
  ],
});
