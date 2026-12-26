import { rule as ioInLoop } from '../../../rules/loops/no-io-in-loop.mts';
import { ormProject } from '../../../test-support/projects/orm-project.mts';
import { typeormCases, prismaCases } from '../../../test-support/queries/batch-cases.mts';
import { IOREDIS_HEAD, redisCases } from '../../../test-support/queries/redis-cases.mts';
import { writeCases, INSERT_HEAD } from '../../../test-support/queries/write-cases.mts';

const typeorm = typeormCases(ormProject('edge-lookups'));
const prisma = prismaCases(ormProject('edge-prisma'));
const redis = redisCases(ormProject('edge-redis'), IOREDIS_HEAD);
const writes = writeCases(ormProject('edge-writes'));
const inserts = writeCases(ormProject('edge-inserts', { dependencies: ['typeorm', 'pg'] }));

const taken = (name: string) =>
  Array.from({ length: 50 }, (_, index) => (index === 0 ? name : `${name}${String(index + 1)}`))
    .map((each) => `declare const ${each}: number;`)
    .join('\n');
const run = (body: string, head = '') => `${head}export async function run() {\n${body}\n}\n`;
const loop = (statement: string, head = '') =>
  run(`for (const id of ids) {\n${statement}\n}`, head);
const lookup = 'const user = await repo.findOneBy({ id });\nconsole.log(user);';

typeorm.project.tester.run('no-io-in-loop: typeorm lookups that stay one at a time', ioInLoop, {
  valid: [],
  invalid: [
    typeorm.declines(
      loop('const user = await /* why */ repo.findOneBy({ id });\nconsole.log(user);'),
    ),
    typeorm.declines(loop(lookup, 'declare const In: number;\n')),
    typeorm.declines(loop(lookup, `${taken('part')}\n`)),
    typeorm.declines(
      loop(
        'const user = await repos[id].findOneBy({ id });\nconsole.log(user);',
        'declare const repos: Repository<User>[];\n',
      ),
    ),
    typeorm.declines(
      run(
        'for (const flag of flags) {\nconst user = await repo.findOneBy({ name: flag });\nconsole.log(user);\n}',
        'declare const flags: boolean[];\n',
      ),
    ),
    typeorm.declines(loop('const found = await repo.find({ order: { id: "ASC" } });\nuse(found);')),
  ],
});

prisma.project.tester.run('no-io-in-loop: prisma lookups that stay one at a time', ioInLoop, {
  valid: [],
  invalid: [
    prisma.declines(loop('const user = await prisma.user.findUnique({ select: { id: true } });')),
  ],
});

const get = 'const value = await redis.get(id);\nuse(value);';

redis.project.tester.run('no-io-in-loop: redis reads that stay one at a time', ioInLoop, {
  valid: [],
  invalid: [
    redis.declines(loop(get, `${taken('keys')}\n`)),
    redis.declines(loop('const value = await redis.get(...[id]);\nuse(value);')),
  ],
});

const insert = (body: string, head = '') => `${INSERT_HEAD}${head}${run(body)}`;
const inserting = (data: string) => `for (const row of rows) {\nawait repo.insert(${data});\n}`;

writes.project.tester.run('no-io-in-loop: writes that stay one at a time', ioInLoop, {
  valid: [],
  invalid: [
    writes.declines(loop('await repo.delete(...[id]);')),
    writes.declines(
      loop(
        'await plains.delete(id);',
        "import { Plain } from './entities';\ndeclare const plains: Repository<Plain>;\n",
      ),
    ),
  ],
});

inserts.project.tester.run('no-io-in-loop: inserts that stay one at a time', ioInLoop, {
  valid: [],
  invalid: ['{ name: delete row.name }', '{ name: row.name }'].map((data, index) => ({
    ...inserts.project.typed(insert(inserting(data), index === 0 ? '' : `${taken('part')}\n`)),
    errors: [{ messageId: 'query' }],
  })),
});
