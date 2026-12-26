import { expect, it } from 'vitest';
import { probed } from '../../../test-support/probes/probe.mts';
import { readMentions } from './read-mentions.mts';

function mentionsOf(query: string) {
  const [read] = probed(
    `const rows = await ${query};`,
    'AwaitExpression > .argument',
    (node, { sourceCode }) => readMentions(node, sourceCode.visitorKeys),
  );
  return read;
}

function guards(query: string): Record<string, string[]> {
  const tables = mentionsOf(query)?.tables ?? [];
  return Object.fromEntries(
    tables.map(({ table, columns, helpers }) => [String(table), [...columns.values(), ...helpers]]),
  );
}

it.each([
  ["db.selectFrom('users as u').where('u.deleted_at', 'is', null)", { user: ['deleted_at'] }],
  ["db.selectFrom('users').where('x.deletedAt', 'is', null)", { user: [] }],
  ["db.selectFrom('users').where('status', '=', 'archived')", { user: [] }],
  ["db.selectFrom('users').whereNull('deleted_at')", { user: ['deleted_at'] }],
  ["db.selectFrom('users').where(`deleted_at is ${value}`)", { user: ['deleted_at'] }],
  ['db.select().from(users).where(isNull(users.deletedAt))', { user: ['deletedAt'] }],
  ['db.select().from(users).where(users[deletedAt])', { user: [] }],
  ["prisma.user.findMany({ where: { 'deletedAt': null } })", { user: ['deletedAt'] }],
  ['prisma.user.findMany({ where: { [`deletedAt`]: null, 5: 1 } })', { user: [] }],
  ['prisma.user.findMany({ include: { posts: { where: { deletedAt: null } } } })', { user: [] }],
  ['userRepository.find({ where: notDeleted(User) })', { user: ['notDeleted'] }],
  ["userRepository.find(only('active', scopes.active))", { user: ['active'] }],
])('names the filters of %s', (query, expected) => {
  expect(guards(query)).toEqual(expected);
});

it.each([
  ["db.selectFrom('users').innerJoin('posts as p', 'x').where('p.deleted_at', 'is', null)", 'post'],
  [
    "repo.createQueryBuilder('u').from(User).leftJoin('posts', 'p').where('p.deleted_at IS NULL').getMany()",
    'post',
  ],
  ['db.select().from(users).leftJoin(posts, on).where(isNull(posts.deletedAt))', 'post'],
])('gives the filter to the joined table in %s', (query, table) => {
  expect(guards(query)).toEqual({
    user: [],
    [table]: [expect.stringMatching(/^deleted_?At$/iu)],
  });
});

it.each([
  ["source.createQueryBuilder(User, 'u').leftJoin('u.posts', 'p').getMany()"],
  ['db.select().from(users).leftJoin(sub.query(), on)'],
  ['db.select().from(users).leftJoin()'],
])('adds no table for the join in %s', (query) => {
  expect(guards(query)).toEqual({ user: [] });
});

it.each([
  ['userRepository.find({ withDeleted: true })', true],
  ["userRepository.find({ 'withDeleted': true })", true],
  ['userRepository.find({ where })', false],
])('knows whether %s asks for deleted rows', (query, acknowledged) => {
  expect(mentionsOf(query)?.acknowledged).toBe(acknowledged);
});

it('reads nothing from a call that names no table', () => {
  expect(mentionsOf('em.find(entity)')).toBe(undefined);
  expect(mentionsOf('load()')).toBe(undefined);
});
