import { readFileSync } from 'node:fs';
import path from 'node:path';
import { scratchTrees } from '../../../../../../../../shared/test-support/scratch-trees.mts';
import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-unordered-query.mts';

const schema = path.resolve(
  import.meta.dirname,
  '../../../../../../../../engine/tests/fixtures/typescript-data-rules/prisma/schema.prisma',
);
const root = scratchTrees('nitpicker-relation-rows-')({
  'package.json': '{}',
  'prisma/schema.prisma': readFileSync(schema, 'utf8'),
});
const filename = path.join(root, 'src/query.ts');
const find = (delegate: string, include: string) => ({
  filename,
  code: `export async function f(prisma, id, n) { return prisma${delegate}.findUnique({ where: { id }, include: ${include} }); }`,
});
const errors = [{ messageId: 'page' }];

typescriptRuleTester().run('no-unordered-query: one row of a Prisma relation', rule, {
  valid: [
    find('.folder', '{ members: { where: { userId: id }, take: 1 } }'),
    find(
      '.folder',
      '{ members: { where: { userId: id, role: n }, take: 1, select: { role: true } } }',
    ),
    find('.folder', '{ members: { where: { userId: { equals: id } }, take: 1 } }'),
    find('.folder', '{ members: { where: { badge: id }, take: 1 } }'),
    find('.folder', '{ members: { where: { id }, take: 1 } }'),
    find('.folder', '{ members: { where: n ? { userId: id } : { badge: id }, take: 1 } }'),
    find('.folder', '{ members: { include: { tasks: { where: { day: n }, take: 1 } } } }'),
    find('.folder', '{ drafts: { where: { title: n }, take: 1 } }'),
    find('.folder', '{ drafts: { where: { key: n }, take: 1 } }'),
    find('.folder', '{ owners: { where: { key: n }, take: 1 } }'),
    find('.task', '{ member: { include: { tasks: { where: { day: n }, take: 1 } } } }'),
    find('.unknown', '{ parts: { where: { id }, take: 1 } }'),
    find('.folder', '{ members: { where: { userId: id }, take: 2 } }'),
    find('.folder', '{ members: { where: { userId: n ? id : "none" }, take: 1 } }'),
    find('.folder', '{ members: { where: { userId: id ?? n }, take: 1 } }'),
    find('.folder', '{ pages: { where: { id, version: n }, take: 1 } }'),
    find('.folder', '{ pages: { where: { title: n }, take: 1 } }'),
  ],
  invalid: [
    find('[n]', '{ members: { where: { userId: id }, take: 1 } }'),
    find('.folder', '{ members: { take: 1 } }'),
    find('.folder', '{ members: { where: { role: n }, take: 1 } }'),
    find('.folder', '{ members: { where: { userId: { in: [id, n] } }, take: 1 } }'),
    find('.folder', '{ members: { where: { OR: [{ userId: id }] }, take: 1 } }'),
    find('.folder', '{ members: { where: { userId: id }, take: 1, skip: 1 } }'),
    find('.folder', '{ members: { where: n ? { userId: id } : {}, take: 1 } }'),
    find('.folder', '{ members: { include: { tasks: { where: { slot: n }, take: 1 } } } }'),
    find('.folder', '{ checks: { where: { title: n }, take: 1 } }'),
    find('.folder', '{ notes: { where: { text: n }, take: 1 } }'),
    find('.folder', '{ parts: { where: { userId: id }, take: 1 } }'),
    find('.folder', '{ missing: { where: { userId: id }, take: 1 } }'),
    find('.folder', '{ [n]: { where: { userId: id }, take: 1 } }'),
    find('.unknown', '{ members: { where: { userId: id }, take: 1 } }'),
    find('.folder', '{ members: { where: { userId: n ? id : undefined }, take: 1 } }'),
    find('.folder', '{ members: { where: { userId: id ?? undefined }, take: 1 } }'),
    find('.folder', '{ members: { where: { userId: undefined }, take: 1 } }'),
    find('.folder', '{ members: { where: { userId: { equals: null } }, take: 1 } }'),
    find('.folder', '{ members: { where: { badge: null }, take: 1 } }'),
    find('.folder', '{ pages: { where: { id }, take: 1 } }'),
    find('.folder', '{ pages: { where: { slug: n }, take: 1 } }'),
    find('.folder', '{ pages: { where: { code: n }, take: 1 } }'),
    find('.folder', '{ marks: { where: { id }, take: 1 } }'),
    {
      ...find('.folder', '{ members: { where: { userId: id }, take: 1 } }'),
      filename: '/none/a.ts',
    },
  ].map((form) => ({ ...form, errors })),
});
