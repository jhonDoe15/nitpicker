import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { rule as ioInLoop } from '../../../rules/loops/no-io-in-loop.mts';
import { ormProject } from '../../../test-support/projects/orm-project.mts';

const project = ormProject('edge-javascript');
writeFileSync(
  path.join(project.root, 'tsconfig.json'),
  JSON.stringify({
    compilerOptions: {
      strict: true,
      allowJs: true,
      checkJs: true,
      module: 'esnext',
      moduleResolution: 'bundler',
      target: 'es2022',
      noEmit: true,
      types: [],
      lib: ['ES2022'],
    },
    include: ['src'],
  }),
);

function javascript(name: string, code: string) {
  const filename = path.join(project.root, 'src', `${name}.js`);
  writeFileSync(filename, code);
  return { filename, code };
}

const redis = [
  "import Redis from 'ioredis';",
  'const redis = new Redis();',
  "const ids = ['a'];",
].join('\n');
const prisma = [
  "import { PrismaClient } from '@prisma/client';",
  'const prisma = new PrismaClient();',
  'const ids = [1];',
].join('\n');
const run = (head: string, ...body: string[]) =>
  [head, 'export async function run() {', ...body, '}', ''].join('\n');

const cached = run(
  redis,
  '  for (const id of ids) {',
  '    const value = await redis.get(id);',
  '    console.log(value);',
  '  }',
);
const batched = run(
  redis,
  '  const valueByKey = new Map();',
  '  for (let index = 0; index < ids.length; index += 500) {',
  '    const part = ids.slice(index, index + 500);',
  '    const values = await redis.mget(part);',
  '    for (const [offset, key] of part.entries()) {',
  '      valueByKey.set(key, values[offset] ?? null);',
  '    }',
  '  }',
  '  for (const id of ids) {',
  '    const value = valueByKey.get(id) ?? null;',
  '    console.log(value);',
  '  }',
);
const found = run(
  prisma,
  '  for (const id of ids) {',
  '    const user = await prisma.user.findUnique({ where: { id } });',
  '    console.log(user);',
  '  }',
);
const looked = run(
  prisma,
  '  const usersById = new Map();',
  '  for (let index = 0; index < ids.length; index += 500) {',
  '    const part = ids.slice(index, index + 500);',
  '    for (const row of await prisma.user.findMany({ where: { id: { in: part } } })) {',
  '      usersById.set(row.id, row);',
  '    }',
  '  }',
  '  for (const id of ids) {',
  '    const user = usersById.get(id) ?? null;',
  '    console.log(user);',
  '  }',
);

const typeorm = [
  "import { Repository } from 'typeorm';",
  "import { User } from './entities';",
  '/** @type {Repository<User>} */',
  'const repo = User.repository;',
  'const ids = [1];',
].join('\n');
const stored = run(
  typeorm,
  '  for (const id of ids) {',
  '    const user = await repo.findOneBy({ id });',
  '    console.log(user);',
  '  }',
);
const held = run(
  typeorm.replace('{ Repository }', '{ Repository, In }'),
  '  const usersById = new Map();',
  '  for (let index = 0; index < ids.length; index += 500) {',
  '    const part = ids.slice(index, index + 500);',
  '    for (const row of await repo.findBy({ id: In(part) })) {',
  '      usersById.set(row.id, row);',
  '    }',
  '  }',
  '  for (const id of ids) {',
  '    const user = usersById.get(id) ?? null;',
  '    console.log(user);',
  '  }',
);

project.tester.run('no-io-in-loop: typeorm lookups in JavaScript carry no types', ioInLoop, {
  valid: [],
  invalid: [
    {
      ...javascript('stored', stored),
      errors: [{ messageId: 'query', suggestions: [{ messageId: 'batchLookup', output: held }] }],
    },
  ],
});

project.tester.run('no-io-in-loop: batched suggestions in JavaScript carry no types', ioInLoop, {
  valid: [],
  invalid: [
    {
      ...javascript('cached', cached),
      errors: [
        { messageId: 'cacheQuery', suggestions: [{ messageId: 'batchMget', output: batched }] },
      ],
    },
    {
      ...javascript('found', found),
      errors: [{ messageId: 'query', suggestions: [{ messageId: 'batchLookup', output: looked }] }],
    },
  ],
});
