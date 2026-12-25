import path from 'node:path';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-unbounded-query-array.mts';

const DRIZZLE = `import { inArray } from 'drizzle-orm';
import { db, orders } from './db.ts';
import { LIVE_STATES } from './states.ts';`;
const LIMITED =
  'const rows = await db.select().from(orders).orderBy(orders.id).limit(50); const all = rows.map((row) => row.id);';
const FOUND = 'const found = await db.select().from(orders).where(id);';
const drizzle = (body: string) =>
  `${DRIZZLE}\nexport async function f(ids: string[], given: { ids?: string[] }, id: string) { ${body} }`;
const find = (list: string) =>
  `return db.select().from(orders).where(inArray(orders.id, ${list}));`;
const typeorm = (body: string) =>
  `import { In, type Repository } from 'typeorm';\nexport async function f(repo: Repository<any>, qb: any, ids: string[]) { ${body} }`;
const invalid = (name: string, codes: readonly string[]) =>
  codes.map((code) => ({ code, errors: [{ messageId: 'inList' as const, data: { name } }] }));

typescriptRuleTester().run('no-unbounded-query-array: lists that grow', rule, {
  valid: [
    drizzle(`${LIMITED} all.push(id); ${find('all')}`),
    drizzle(`${LIMITED} all.push(...['a', 'b']); ${find('all')}`),
    drizzle(`${LIMITED} all.splice(0, 3); ${find('all')}`),
    drizzle(`${LIMITED} for (const state of LIVE_STATES) all.push(state); ${find('all')}`),
    drizzle(`const states = ['a']; if (id) states.push('b'); ${find('states')}`),
    drizzle(`const states = ['a']; states.unshift(...LIVE_STATES); ${find('states')}`),
    drizzle(`${LIMITED} all.push(...ids); if (all.length > 500) throw id; ${find('all')}`),
    drizzle(`const all = new Set([id]); all.add('b'); ${find('[...all]')}`),
    drizzle(
      `${FOUND} if (found.length === 0) return []; const all = found.map((row) => row.id); all.push('all'); ${find('all')}`,
    ),
    drizzle(`const all = ids.map(trim); if (ids.length > 0) { all.push('me'); } ${find('all')}`),
    drizzle(
      `const all = ids.map(trim); if (ids.length > 9) throw id; all.push(...LIVE_STATES); ${find('[...all]')}`,
    ),
    ...[
      'let step = 0; step < 10; step += 1',
      'let step = 0; step <= MAX_STEPS; step += 1',
      'let step = 0; step < limits.MAX_STEPS; step += 1',
      'let step = 0; 10 > step; step += 1',
      'let step = 9; step >= 0; step -= 1',
      'let step = 0; id && step < 5 * 2; step += 1',
    ].map((loop) => drizzle(`const all = [id]; for (${loop}) all.push(next(id)); ${find('all')}`)),
    drizzle(`${LIMITED} ${find('[id, ...all]')}`),
    drizzle(`${LIMITED} ${find('[id, ...all, ...LIVE_STATES]')}`),
    drizzle(`if (ids.length > 500) throw id; ${find('[id, ...ids]')}`),
  ],
  invalid: [
    ...invalid('all', [
      drizzle(`${LIMITED} all.push(...ids); ${find('all')}`),
      drizzle(`${LIMITED} all.unshift(...ids); ${find('all')}`),
      drizzle(`${LIMITED} all.splice(0, 0, ...ids); ${find('all')}`),
      drizzle(`${LIMITED} for (const each of ids) { all.push(each); } ${find('all')}`),
      drizzle(`${LIMITED} while (id) all.push(next()); ${find('all')}`),
      drizzle(`${LIMITED} ids.forEach((each) => all.push(each)); ${find('all')}`),
      drizzle(`${LIMITED} if (rows.length > 0) all.push(...ids); ${find('all')}`),
      drizzle(`const all = ['a']; all.push(...ids); ${find('all')}`),
      drizzle(`const all: string[] = []; all.push(id); ${find('all')}`),
      drizzle(
        `const all = ids.map(trim); if (ids.length > 9) throw id; all.push(...given.ids); ${find('all')}`,
      ),
      drizzle(
        `const all = ids.map(trim); if (ids.length > 9) throw id; while (id) all.push(next()); ${find('all')}`,
      ),
      ...[
        ';;',
        'let step = 0; step < id; step += 1',
        'let step = 0; step !== 10; step += 1',
        'let step = 0; next(step); step += 1',
        'let step = id; step > 0; step -= 1',
        'let step = 0; id < 10; step += 1',
        'let step = 0; id || step < 10; step += 1',
        'step = 0; step < 10; step += 1',
      ].map((loop) =>
        drizzle(`const all = [id]; for (${loop}) all.push(next(id)); ${find('all')}`),
      ),
    ]),
    ...invalid('[...all]', [
      drizzle(
        `const all = new Set([id]); for (const each of ids) all.add(each); ${find('[...all]')}`,
      ),
    ]),
    ...invalid('[id, ...ids]', [drizzle(find('[id, ...ids]'))]),
    ...invalid('[id, ...new Set(ids)]', [drizzle(find('[id, ...new Set(ids)]'))]),
    ...invalid('[id, ...(await load())]', [drizzle(find('[id, ...(await load())]'))]),
  ],
});

typescriptRuleTester().run('no-unbounded-query-array: a choice between lists', rule, {
  valid: [
    drizzle(find(`ids.length > 0 ? ids : ['']`)),
    drizzle(`const all = ids.length > 0 ? ids : ['']; ${find('all')}`),
    drizzle(`const all = id ? ids : ['']; if (all.length > 500) throw id; ${find('all')}`),
    drizzle(find(`id ? LIVE_STATES : undefined`)),
    drizzle(find(`id && ['a']`)),
    drizzle(find(`id ? null : ['a']`)),
    typeorm(
      `return qb.andWhere('item.id IN (:...ids)', { ids: ids.length > 0 ? ids : [''] }).getMany();`,
    ),
  ],
  invalid: [
    ...invalid('given.ids ?? []', [
      drizzle(find('given.ids ?? []')),
      `import knex from 'knex';\nexport const f = (db, given) => knex('t').whereIn('id', given.ids ?? []);`,
    ]),
    ...invalid(`id ? ids : ['']`, [
      drizzle(find(`id ? ids : ['']`)),
      typeorm(
        `const id = 1; return qb.andWhere('item.id IN (:...ids)', { ids: id ? ids : [''] }).getMany();`,
      ),
    ]),
    ...invalid('id && ids', [drizzle(find('id && ids'))]),
  ],
});

const KNEX = "import knex from 'knex';\nimport { chunkArray } from './lists.ts';";
const PLACEHOLDERS = "ids.map(() => '?').join(',')";
const LOADER = `${DRIZZLE}\nimport DataLoader from 'dataloader';\nimport { settings } from './settings.ts';`;
const loader = (options: string) =>
  `${LOADER}\nexport const users = new DataLoader(async (ids: readonly string[]) => { ${find('ids')} }${options});`;
const namedLoader = (options: string) =>
  `${LOADER}\nasync function load(ids: readonly string[]) { ${find('ids')} }\nexport const users = new DataLoader(load${options});`;
const PAGED = 'find({ take: 50, order: { id: "ASC" } })';

typescriptRuleTester().run('no-unbounded-query-array: chunks, pages and loaders', rule, {
  valid: [
    `${KNEX}\nexport async function f(rows: { id: string }[]) { const parts = chunkArray(rows, 500); for (const part of parts) { const ids = part.map((row) => row.id); await knex.raw(\`update t set a = 1 where id in (\${${PLACEHOLDERS}})\`, ids); } }`,
    typeorm(
      `const [rows, total] = await repo.findAndCount({ take: 50, order: { id: 'ASC' } }); log(total); return repo.find({ where: { id: In(rows.map((row) => row.id)) } });`,
    ),
    typeorm(
      `const { rows } = await repo.findAndCountAll({ limit: 50 }); return repo.find({ where: { id: In(rows.map((row) => row.id)) } });`,
    ),
    loader(', { maxBatchSize: 100 }'),
    loader(', { cache: false, maxBatchSize: 2 * 100 }'),
    namedLoader(', { maxBatchSize: 100 }'),
  ],
  invalid: [
    ...invalid('ids', [
      loader(''),
      loader(', { cache: false }'),
      loader(', { ...settings }'),
      loader(', { maxBatchSize: Infinity }'),
      loader(', { maxBatchSize: Number.POSITIVE_INFINITY }'),
      loader(', { maxBatchSize: undefined }'),
      namedLoader(''),
    ]),
    ...invalid('ids', [
      typeorm(
        `const { ids } = await repo.findAndCount({ take: 50 }); return repo.find({ where: { id: In(ids) } });`,
      ).replace(', ids: string[]', ''),
    ]),
    ...invalid('this array', [
      typeorm(
        `const rows = await repo.${PAGED.replace('50', 'Number.MAX_SAFE_INTEGER')}; return repo.find({ where: { id: In(rows.map((row) => row.accountId)) } });`,
      ),
    ]),
  ],
});

const parsed = (transform: string) =>
  `import { z } from 'zod';\n${drizzle(`const Ids = z.array(z.string()).max(100)${transform}; const all = Ids.parse(given); ${find('all')}`)}`;

typescriptRuleTester().run('no-unbounded-query-array: schemas that change the list', rule, {
  valid: [
    parsed('.transform((list) => list.map((each) => each.trim()))'),
    parsed('.transform((list) => [...new Set(list)].sort())'),
  ],
  invalid: invalid('all', [
    parsed('.transform((list) => list.flatMap((each) => children(each)))'),
    parsed('.transform((list) => expand(list))'),
    parsed('.transform(expand)'),
    parsed('.transform(([first]) => ids)'),
    parsed('.pipe(Other)'),
  ]),
});

const KINDS = `${DRIZZLE}
import { Kind, LEVELS, NAMES, type Filter, type Name, type State } from './kinds.ts';
import * as all from './kinds.ts';`;
const filename = path.resolve(
  import.meta.dirname,
  '../../../../../../../engine/tests/fixtures/typescript-data-rules/no-unbounded-query-array/array-99.ts',
);
const typed = (parameters: string, body: string) => ({
  filename,
  code: `${KINDS}\nenum Own { A, B }\ntype Role = 'admin' | 'owner' | null;\nexport async function f(${parameters}) { ${body} }`,
});

typescriptRuleTester().run('no-unbounded-query-array: lists of a few values', rule, {
  valid: [
    typed('list: Own[]', find('list')),
    typed('list: readonly Role[]', find('list')),
    typed("list: ('draft' | 'sent')[]", find('list')),
    typed('list: Array<Role | State>', find('list')),
    typed('list: Kind[]', find('list')),
    typed('list: all.Kind[]', find('list')),
    typed('list: State[] | undefined', find('list ?? []')),
    typed('list: Kind[]', find('[...new Set(list)]')),
    typed('list: Kind[]', find("list.filter((kind) => kind !== 'a')")),
    typed('list: Kind[]', `const own = Array.from(new Set(list)); ${find('own')}`),
    typed('filter: Filter', find('filter.kinds')),
    typed('{ kinds }: Filter', find('kinds')),
    typed('list: (typeof LEVELS)[number][]', find('list')),
    typed('list: (keyof typeof LEVELS)[]', find('list')),
    typed('list: boolean[]', find('list')),
    typed('given: string', `let list: Kind[]; list = load(given); ${find('list')}`),
  ],
  invalid: [
    { ...typed('list: Name[]', find('list')), name: 'list' },
    { ...typed('list: string[]', find('list')), name: 'list' },
    { ...typed('list: (Role | string)[]', find('list')), name: 'list' },
    { ...typed('list: (typeof NAMES)[number][]', find('list')), name: 'list' },
    { ...typed("list: Filter['names']", find('list')), name: 'list' },
    { ...typed("list: Filter['names'][number][]", find('list')), name: 'list' },
    { ...typed('list: (typeof Kind)[number][]', find('list')), name: 'list' },
    { ...typed('list: Missing[]', find('list')), name: 'list' },
    { ...typed('filter: Filter', find('filter.names')), name: 'filter.names' },
    {
      ...typed('list: Kind[]', find('list.map((kind) => ids[kind])')),
      name: 'list.map((kind) => ids[kind])',
    },
  ].map(({ name, ...code }) => ({
    ...code,
    errors: [{ messageId: 'inList' as const, data: { name } }],
  })),
});
