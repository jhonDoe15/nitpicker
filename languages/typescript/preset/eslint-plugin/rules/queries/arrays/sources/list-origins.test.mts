import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../no-unbounded-query-array.mts';

const DRIZZLE = `import { eq, inArray } from 'drizzle-orm';
import { db, orders, users } from './db.ts';`;
const ZOD = "import { inArray } from 'drizzle-orm';\nimport * as z from 'zod/v4';";
const ROWS = 'db.select().from(orders).where(eq(orders.on, true))';
const FIND = (list: string) => `return db.select().from(users).where(inArray(users.id, ${list}));`;
const drizzle = (body: string) => `${DRIZZLE}\nexport async function f(id, n) { ${body} }`;
const zod = (schema: string, body: string) =>
  `${ZOD}\n${schema}\nexport async function f(db, users, body) { ${body} }`;
const local = (declaration: string, calls: string) =>
  `import { inArray } from 'drizzle-orm';\nimport { chunk } from 'lodash';\n${declaration}\nexport async function f(db, ids, more) { ${calls} }`;
const PART = `async function part(db, list) { return db.select().from(users).where(inArray(users.id, list)); }`;

const valid = (codes: readonly string[]) => codes.map((code) => ({ code }));
const invalid = (name: string, codes: readonly string[]) =>
  codes.map((code) => ({ code, errors: [{ messageId: 'inList' as const, data: { name } }] }));

typescriptRuleTester().run('no-unbounded-query-array: lists of a query with a limit', rule, {
  valid: valid([
    drizzle(`const rows = await ${ROWS}.limit(n); ${FIND('rows.map((row) => row.id)')}`),
    drizzle(`const query = ${ROWS}.limit(5); const rows = await query; ${FIND('rows.map(idOf)')}`),
    drizzle(`const ids = (await ${ROWS}.limit(5)).filter(Boolean).map(idOf); ${FIND('ids')}`),
    drizzle(`const rows = (await ${ROWS}.limit(5)) ?? []; ${FIND('Array.from(new Set(rows))')}`),
    drizzle(`const rows = n ? await ${ROWS}.limit(5) : []; ${FIND('rows')}`),
    drizzle(`const rows = n ? [] : await ${ROWS}.limit(5); ${FIND('rows')}`),
    drizzle(
      `const [rows, total] = await Promise.all([${ROWS}.limit(5), db.$count(orders)]); ${FIND('rows.map(idOf)')}`,
    ),
    drizzle(
      `const options = { take: 20 }; const rows = await db.order.findMany(options); ${FIND('rows.map(idOf)')}`,
    ),
    drizzle(`const rows = await db.order.findAll({ where: { id }, limit: n }); ${FIND('rows')}`),
  ]),
  invalid: [
    ...invalid('ids', [
      drizzle(`const ids = (await ${ROWS}.limit(undefined)).map(idOf); ${FIND('ids')}`),
      drizzle(`const ids = (await ${ROWS}.limit(null)).map(idOf); ${FIND('ids')}`),
      drizzle(`const ids = (await ${ROWS}.limit()).map(idOf); ${FIND('ids')}`),
      drizzle(`const ids = (await ${ROWS}.limit(n.length)).map(idOf); ${FIND('ids')}`),
      drizzle(`const ids = (await ${ROWS}.limit((eb) => eb.x)).map(idOf); ${FIND('ids')}`),
      drizzle(`const ids = (await ${ROWS}.limit(5)).flatMap(itemsOf); ${FIND('ids')}`),
      drizzle(`const ids = await ${ROWS}.limit(5).then(itemsOf); ${FIND('ids')}`),
      drizzle(`const { ids } = await ${ROWS}.limit(5); ${FIND('ids')}`),
      drizzle(`let ids = await ${ROWS}.limit(5); ids = [...ids, ...n]; ${FIND('ids')}`),
      drizzle(`const [ids] = await Promise.race([${ROWS}.limit(5)]); ${FIND('ids')}`),
      drizzle(`const [, ids] = await Promise.all([${ROWS}.limit(5), ${ROWS}]); ${FIND('ids')}`),
      drizzle(`const [, ...ids] = await Promise.all([${ROWS}.limit(5)]); ${FIND('ids')}`),
      drizzle(`const ids = (await db.order.findMany({ ...n })).map(idOf); ${FIND('ids')}`),
      drizzle(`const ids = n || (await ${ROWS}.limit(5)); ${FIND('ids')}`),
      drizzle(`const ids = (await db.order.findMany(n)).map(idOf); ${FIND('ids')}`),
      drizzle(`const { [n]: ids } = await ${ROWS}.limit(5); ${FIND('ids')}`),
      drizzle(`const ids = n ? await ${ROWS}.limit(5) : id; ${FIND('ids')}`),
    ]),
    ...invalid('n[id]', [drizzle(FIND('n[id]'))]),
  ],
});

typescriptRuleTester().run('no-unbounded-query-array: lists that a schema limits', rule, {
  valid: valid([
    zod(
      'const Ids = z.array(z.string()).length(3);',
      `const ids = Ids.parse(body); ${FIND('ids')}`,
    ),
    zod('const Ids = z.string().array().nonempty().max(9);', FIND('Ids.parse(body)')),
    zod(
      'const Ids = z.array(z.string()).max(9); const Body = z.object({ list: z.object({ ids: Ids.optional() }) });',
      `const { list: { ids = [] } } = await Body.parseAsync(body); ${FIND('ids')}`,
    ),
    zod(
      'const Base = z.object({ ids: z.array(z.string()).max(9) }); const Body = Base.extend({ on: z.boolean() });',
      `const input = Body.parse(body); ${FIND('input.ids')}`,
    ),
    zod(
      'const Body = z.object({ ids: z.array(z.string()).max(9) }).strict();',
      `const result = Body.safeParse(body); if (!result.success) return; ${FIND('result.data.ids')}`,
    ),
  ]),
  invalid: [
    ...invalid('ids', [
      zod('const Ids = z.array(z.string().max(9));', `const ids = Ids.parse(body); ${FIND('ids')}`),
      zod(
        'const Ids = z.array(z.string()).max(9).transform(grow);',
        `const ids = Ids.parse(body); ${FIND('ids')}`,
      ),
      zod('', `const ids = load().parse(body); ${FIND('ids')}`),
      zod('', `const ids = load()[body](body); ${FIND('ids')}`),
      zod('const Body = z.object(shape);', `const { ids } = Body.parse(body); ${FIND('ids')}`),
      zod('const Body = z.object({});', `const { a: { ids } } = Body.parse(body); ${FIND('ids')}`),
      zod('const Ids = other.array().max(9);', `const ids = Ids.parse(body); ${FIND('ids')}`),
      zod(
        'const Base = z.object({ ids: z.array(z.string()).max(9) }); const Body = Base.extend({ ids: z.array(z.string()) });',
        `const { ids } = Body.parse(body); ${FIND('ids')}`,
      ),
      zod(
        'const Body = z.object({ more: z.array(z.string()).max(9) });',
        `const { ids } = Body.parse(body); ${FIND('ids')}`,
      ),
      zod(
        'const Body = z.object({ ids: z.array(z.string()).max(9) }).transform(grow);',
        `const { ids } = Body.parse(body); ${FIND('ids')}`,
      ),
      zod(
        'const Body = z.object({ ids: z.array(z.string()).max(9) });',
        `const { ids } = Body.safeParse(body); ${FIND('ids')}`,
      ),
      zod('const Ids = z.array(z.string()).max(9);', `const ids = Ids.check(body); ${FIND('ids')}`),
    ]),
  ],
});

typescriptRuleTester().run('no-unbounded-query-array: lists that the code fixes', rule, {
  valid: valid([
    drizzle(`const ids = n ? ['a'] : id ? ['b'] : ['a', 'b']; ${FIND('ids')}`),
    drizzle(FIND('[...lists.ADMIN_ROLES]')),
    drizzle(FIND('lists.ROLES.map(idOf)')),
    `import { ROLES } from './roles.ts';\n${drizzle(FIND('ROLES'))}`,
    drizzle(`for (const ids of (0, lists.chunkIds)(n)) { ${FIND('ids')} }`),
    drizzle(`for (const ids of (0, chunk_1.default)(n, 9)) { ${FIND('ids')} }`),
  ]),
  invalid: [
    ...invalid('ids', [
      drizzle(`const ids = n ? ['a'] : id; ${FIND('ids')}`),
      drizzle(`for (const ids of (0, lists.default)(n, 9)) { ${FIND('ids')} }`),
      drizzle(`for (const ids of (0, chunk)(n, 9)) { ${FIND('ids')} }`),
    ]),
    ...invalid('IDS', [drizzle(`const IDS = await load(n); ${FIND('IDS')}`)]),
    ...invalid('lists.Roles', [drizzle(FIND('lists.Roles'))]),
    ...invalid('IDS.ids', [drizzle(FIND('IDS.ids'))]),
  ],
});

typescriptRuleTester().run('no-unbounded-query-array: functions that only get chunks', rule, {
  valid: valid([
    local(PART, 'for (const some of chunk(ids, 9)) await part(db, some);'),
    local(PART, 'await part(db, ids.slice(0, 9)); await part(db, ["a", "b"]);'),
    local(PART, 'await Promise.all(chunk(ids, 9).map((some) => part(db, some)));'),
    local(PART, 'await part(db, more ? ["a"] : ["a", "b"]);'),
    local(PART, 'for (const some of (0, lists.chunkIds)(ids)) await part(db, some);'),
    local(
      'const part = async (list, db) => db.select().from(users).where(inArray(users.id, list.map(idOf)));',
      'for (let at = 0; at < ids.length; at += 9) await part(ids.slice(at, at + 9), db);',
    ),
  ]),
  invalid: [
    ...invalid('list', [
      local(PART, 'return ids;'),
      local(PART, 'await part(db, ids);'),
      local(PART, 'await part(db, chunk);'),
      local(PART, 'await part(db, ids.slice(2, more.length));'),
      local(PART, 'await part(...chunk(ids, 9));'),
      local(PART, 'for (const some of ids) await part(db, some);'),
      local(PART, 'await Promise.all(ids.map((some) => part(db, some)));'),
      local(PART, 'await part(db, ids.slice(0, 9)); return part;'),
      local(`export ${PART}`, 'await part(db, ids.slice(0, 9));'),
      local(
        'export const part = (db, list) => db.select().from(users).where(inArray(users.id, list));',
        'await part(db, ids.slice(0, 9));',
      ),
      local(
        'async function part(db, { list }) { return db.select().from(users).where(inArray(users.id, list)); }',
        'await part(db, { list: ids.slice(0, 9) });',
      ),
      local(
        'const parts = { part: (db, list) => db.select().from(users).where(inArray(users.id, list)) };',
        'await parts.part(db, ids.slice(0, 9));',
      ),
    ]),
  ],
});
