import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { expect, it } from 'vitest';
import { programOf } from '../../../test-support/parser-program.mts';
import { readSite } from './sites.mts';

const NO_READ = 'no read';
const UNKNOWN = 'unknown table';

function tableRead(code: string): string {
  const [statement] = programOf(`(${code});`).body;
  if (statement?.type !== AST_NODE_TYPES.ExpressionStatement) {
    throw new TypeError(`Expected an expression: ${code}`);
  }
  const site = readSite(statement.expression);
  return site === undefined ? NO_READ : (site.table ?? UNKNOWN);
}

it.each([
  ["db.selectFrom('public.orders as o').execute()", 'order'],
  ['db.selectFrom(orders).execute()', UNKNOWN],
  ["db.selectFrom('___').execute()", UNKNOWN],
])('reads the Kysely table of %s', (code, table) => {
  expect(tableRead(code)).toBe(table);
});

it.each([
  ['db.select().from(users)', 'user'],
  ['this.db.selectDistinct(a).from(schema.users)', 'user'],
  ["db.select().from(schema['users'])", UNKNOWN],
  ['items.select().from(users)', NO_READ],
  ['getDb().db.select().from(users)', 'user'],
  ['db().select().from(users)', NO_READ],
  ['db.select().from()', NO_READ],
  ['db.query.users.findFirst()', 'user'],
  ['db.query.users.findFirst', NO_READ],
  ['db.query.users.explain()', NO_READ],
])('reads the Drizzle table of %s', (code, table) => {
  expect(tableRead(code)).toBe(table);
});

it.each([
  ["source.createQueryBuilder(User, 'u').getMany()", 'user'],
  ["this.userRepository.createQueryBuilder('u').getOne()", 'user'],
  ['userRepo.createQueryBuilder().getOne()', 'user'],
  ["createQueryBuilder('u').getOne()", NO_READ],
  ["source.createQueryBuilder(user, 'u').getMany()", NO_READ],
  ["source.createQueryBuilder().select('u').from(User, 'u').getMany()", 'user'],
  ["source.createQueryBuilder().select('u').from('users', 'u').getMany()", 'user'],
  ['source.createQueryBuilder(User).update().getOne()', NO_READ],
  ['source.createQueryBuilder(User).clone()', NO_READ],
])('reads the TypeORM query builder table of %s', (code, table) => {
  expect(tableRead(code)).toBe(table);
});

it.each([
  ["knex('users').where({})", 'user'],
  ["query.from('users').first()", 'user'],
  ["query.into('users').insert({})", NO_READ],
  ['query.from(users).first()', NO_READ],
  ["query['from']('users')", 'user'],
  ["query[from]('users')", NO_READ],
])('reads the Knex table of %s', (code, table) => {
  expect(tableRead(code)).toBe(table);
});

it.each([
  ['prisma.user.findMany()', 'user'],
  ['this.prisma.user.findMany()', 'user'],
  ['(await prisma!.user).findMany()', 'user'],
  ['prisma.$extends.findMany()', NO_READ],
  ['prisma.User.findMany()', NO_READ],
  ['prisma.user().findMany()', NO_READ],
  ['prisma.user.create()', NO_READ],
  ['prisma.user.findMany', NO_READ],
  ['cache.user.findMany()', NO_READ],
])('reads the Prisma table of %s', (code, table) => {
  expect(tableRead(code)).toBe(table);
});

it.each([
  ['this.userRepository.find()', 'user'],
  ['this.#userRepository.find()', 'user'],
  ['getRepository(User).find()', 'user'],
  ['source.getRepository(user).find()', UNKNOWN],
  ['load(User).find()', NO_READ],
  ['load()(User).find()', NO_READ],
  ['em.find(User)', 'user'],
  ["em.find('User')", 'user'],
  ['em.find(new User())', 'user'],
  ['em.find(new entities.User())', UNKNOWN],
  ['em.find()', UNKNOWN],
  ['em.find(5)', UNKNOWN],
  ['items.find(match)', NO_READ],
  ['find(match)', NO_READ],
  ['$.find(match)', NO_READ],
  ['[a].find(match)', NO_READ],
])('reads the repository table of %s', (code, table) => {
  expect(tableRead(code)).toBe(table);
});

it.each([
  ['User.findAll()', 'user'],
  ['userModel.findAll()', 'user'],
  ['User.scope().findAll()', NO_READ],
  ['Object.count()', NO_READ],
  ['users.findAll()', NO_READ],
  ['User', NO_READ],
])('reads the Sequelize table of %s', (code, table) => {
  expect(tableRead(code)).toBe(table);
});
