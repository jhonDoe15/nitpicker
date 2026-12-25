import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-unordered-query.mts';

const DRIZZLE =
  "import { and, eq, or } from 'drizzle-orm';\nimport { db, sessions } from './db.ts';";
const KNEX = "import knex from 'knex';";
const KYSELY = "import { Kysely } from 'kysely';";
const MONGOOSE = `import { model, Schema } from 'mongoose';
const User = model('User', new Schema({ name: String }));`;
const page = (form: string) => [{ messageId: 'page', data: { form } }];

typescriptRuleTester().run('no-unordered-query by what the rows are used for', rule, {
  valid: [
    {
      name: 'rows that are only counted',
      code: `${DRIZZLE}
export async function hasMoreThan(userId: string, n: number) {
  const rows = await db.select({ id: sessions.id }).from(sessions).where(eq(sessions.userId, userId)).limit(n + 1);
  return rows.length > n;
}`,
    },
    {
      name: 'a check that no row is left',
      code: `${DRIZZLE}
export async function removeUnused(agentId: string) {
  const remaining = await db.select().from(sessions).where(eq(sessions.agentId, agentId)).limit(1);
  if (remaining.length === 0) await remove(agentId);
}`,
    },
    {
      name: 'a first row that is only compared with undefined',
      code: `${KYSELY}
export async function isTaken(db: Kysely<Tables>, name: string) {
  const row = await db.selectFrom('user').select('id').where('name', '=', name).limit(1).executeTakeFirst();
  return row !== undefined;
}`,
    },
    {
      name: 'the row of one id',
      code: `${DRIZZLE}
export async function load(id: string) {
  const [session] = await db.select().from(sessions).where(eq(sessions.id, id)).limit(1);
  return session;
}`,
    },
    {
      name: 'the row of one id of one owner',
      code: `${DRIZZLE}
export async function load(id: string, userId: string) {
  const rows = await db.select().from(sessions).where(and(eq(sessions.id, id), eq(sessions.userId, userId))).limit(1);
  return rows[0];
}`,
    },
    {
      name: 'the row of one id in Knex',
      code: `${KNEX}
export const load = (db: Knex, id: string) => db('users').where({ id }).limit(1);`,
    },
    {
      name: 'a batch that is deleted in the same loop',
      code: `export async function removeExpired(prisma) {
  let removed: number;
  do {
    const expired = await prisma.version.findMany({ where: { state: 'expired' }, take: 500 });
    const ids = expired.map((version) => version.id);
    removed = ids.length;
    await prisma.version.deleteMany({ where: { id: { in: ids } } });
  } while (removed === 500);
}`,
    },
    {
      name: 'an options object with an order',
      code: `export async function list(prisma, page: number) {
  const paging = { skip: page * 20, take: 20, orderBy: { id: 'asc' } };
  return prisma.customer.findMany(paging);
}`,
    },
    {
      name: 'an options object that gets its order later',
      code: `export async function list(prisma, page: number) {
  const paging: Paging = { skip: page * 20, take: 20 };
  paging.orderBy = { id: 'asc' };
  return prisma.customer.findMany(paging);
}`,
    },
    {
      name: 'a sorted Mongoose page',
      code: `${MONGOOSE}
export const list = (page: number) => User.find().sort({ _id: 1 }).skip(page * 20).limit(20);`,
    },
  ],
  invalid: [
    {
      name: 'the first session of a user, which can be any of them',
      code: `${DRIZZLE}
export async function sessionOf(userId: string) {
  const rows = await db.select().from(sessions).where(eq(sessions.userId, userId)).limit(1);
  return rows.length === 0 ? undefined : rows[0].data;
}`,
      errors: page('limit(1)'),
    },
    {
      name: 'an id that is only one of two ways to match',
      code: `${DRIZZLE}
export async function load(id: string) {
  const rows = await db.select().from(sessions).where(or(eq(sessions.id, id), eq(sessions.parentId, id))).limit(1);
  return rows[0];
}`,
      errors: page('limit(1)'),
    },
    {
      name: 'rows that are counted and returned',
      code: `${DRIZZLE}
export async function list(userId: string, size: number) {
  const rows = await db.select().from(sessions).where(eq(sessions.userId, userId)).limit(size + 1);
  return { rows: rows.slice(0, size), more: rows.length > size };
}`,
      errors: page('limit(size + 1)'),
    },
    {
      name: 'a batch that is deleted by the caller',
      code: `export async function expired(prisma, before: Date) {
  return prisma.version.findMany({ where: { createdAt: { lt: before } }, take: 500 });
}`,
      errors: page('take: 500'),
    },
    {
      name: 'pages that are walked and deleted by offset',
      code: `export async function removeExpired(prisma, page: number) {
  const expired = await prisma.version.findMany({ skip: page * 500, take: 500 });
  await prisma.version.deleteMany({ where: { id: { in: expired.map((version) => version.id) } } });
}`,
      errors: page('skip: page * 500'),
    },
    {
      name: 'an options object without an order',
      code: `export async function list(prisma, page: number) {
  const paging: Paging = { skip: page * 20, take: 20 };
  return prisma.customer.findMany(paging);
}`,
      errors: page('skip: page * 20'),
    },
    {
      name: 'a Mongoose page without a sort',
      code: `${MONGOOSE}
export const list = (page: number) => User.find().skip(page * 20).limit(20);`,
      errors: page('skip(page * 20)'),
    },
  ],
});
