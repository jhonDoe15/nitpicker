import { rule } from './no-undefined-orm-filter.mts';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';

const tester = typescriptRuleTester();
const lines = (...parts: string[]) => parts.join('\n');
const SETUP = lines('let id: string;', 'beforeAll(async () => { id = await seed(); });');
const teardown = (...body: string[]) => lines('afterAll(async () => {', ...body, '});');
const unset = (name: string, method = 'deleteMany') => ({
  messageId: 'unsetFilter',
  data: { name, method },
});

tester.run('no-undefined-orm-filter', rule, {
  valid: [
    lines(
      SETUP,
      "describe('x', () => {",
      teardown('await db.a.deleteMany({ where: { id } });'),
      '});',
    ),
    lines(
      SETUP,
      "test.describe('x', () => {",
      "describe.skip('y', () => {",
      teardown('await db.a.deleteMany({ where: { id } });'),
      '});',
      '});',
    ),
    lines(SETUP, teardown('if (!id) return;', 'await db.a.deleteMany({ where: { id } });')),
    lines(SETUP, teardown('if (id) { await db.a.deleteMany({ where: { id } }); }')),
    lines(SETUP, teardown('id && (await db.a.deleteMany({ where: { id } }));')),
    lines(
      SETUP,
      teardown('expect(id).toBeDefined();', 'await db.a.deleteMany({ where: { id } });'),
    ),
    lines(SETUP, teardown('await db.a.deleteMany({ where: { id: { in: [id] } } });')),
    lines(SETUP, teardown('await db.a.delete({ where: { id } });')),
    lines(SETUP, teardown('await collection.deleteMany({ id });')),
    lines(SETUP, 'async function clean() { await db.a.deleteMany({ where: { id } }); }'),
    lines("let id = '';", teardown('await db.a.deleteMany({ where: { id } });')),
    lines('const id = randomUUID();', teardown('await db.a.deleteMany({ where: { id } });')),
    lines(
      'let row: { id: string };',
      'beforeAll(async () => { row = await seed(); });',
      teardown('await db.a.deleteMany({ where: { id: row.id } });'),
    ),
    lines(
      'let id: string;',
      'id = compute();',
      teardown('await db.a.deleteMany({ where: { id } });'),
    ),
    teardown('let id: string;', 'id = await seed();', 'await db.a.deleteMany({ where: { id } });'),
    lines(SETUP, teardown('assert.ok(id);', 'await db.a.deleteMany({ where: { id } });')),
    lines(SETUP, teardown('assertDefined(id);', 'await db.a.deleteMany({ where: { id } });')),
    lines(
      SETUP,
      teardown(
        'const ready = Boolean(id);',
        'if (!ready) return;',
        'await db.a.deleteMany({ where: { id } });',
      ),
    ),
    lines(
      SETUP,
      teardown(
        'await db.a.delete({ where: { id } });',
        'await db.b.deleteMany({ where: { id } });',
      ),
    ),
    lines(
      'let id: string;',
      '(() => { id = "x"; })();',
      teardown('await db.a.deleteMany({ where: { id } });'),
    ),
    lines(
      'let id: string;',
      'function init() { id = "x"; }',
      'init();',
      teardown('await db.a.deleteMany({ where: { id } });'),
    ),
    lines(
      'let id = null;',
      'beforeAll(async () => { id = await seed(); });',
      teardown('await db.a.deleteMany({ where: { id } });'),
    ),
    lines(
      'let row: Holder;',
      'beforeAll(async () => { row = await seed(); });',
      teardown('await db.a.deleteMany({ where: { id: row.owner?.id } });'),
    ),
  ],
  invalid: [
    {
      code: lines(
        "import { before, after, describe } from 'node:test';",
        'let id: string;',
        'before(async () => { id = await seed(); });',
        "describe('x', () => { after(async () => { await db.a.deleteMany({ where: { id } }); }); });",
      ),
      errors: [unset('id')],
    },
    {
      code: lines(
        'let id: string;',
        'function useSeed() { beforeAll(async () => { id = await seed(); }); }',
        "describe('b', () => {",
        teardown('await db.a.deleteMany({ where: { id } });'),
        '});',
      ),
      errors: [unset('id')],
    },
    {
      code: lines(
        'let id: string | undefined = undefined;',
        'before(async () => { id = await seed(); });',
        'after(async () => { await db.a.deleteMany({ where: { id } }); });',
      ),
      errors: [unset('id')],
    },
    {
      code: lines(
        'let row: Holder | undefined;',
        "it.each([1])('a', async () => { row = await seed(); });",
        teardown('await db.a.deleteMany({ where: { id: row?.owner.id } });'),
      ),
      errors: [unset('row')],
    },
    {
      code: lines(SETUP, teardown('await db.a.deleteMany({ where: { id } });')),
      errors: [unset('id')],
    },
    {
      code: lines(
        SETUP,
        teardown('await db.a.updateMany({ where: { owner: { id } }, data: {} });'),
      ),
      errors: [unset('id', 'updateMany')],
    },
    {
      code: lines(
        'let user: { id: string } | undefined;',
        'beforeEach(async () => { user = await seed(); });',
        'test.afterEach(async () => { await db.a.deleteMany({ where: { id: user?.id } }); });',
      ),
      errors: [unset('user')],
    },
    {
      code: lines(SETUP, teardown('const where = { id };', 'await db.a.deleteMany({ where });')),
      errors: [unset('id')],
    },
    {
      code: lines(
        'let id: string;',
        "it('creates', async () => { ({ id } = await seed()); });",
        teardown('await db.$transaction([db.a.deleteMany({ where: { id: id! } })]);'),
      ),
      errors: [unset('id')],
    },
  ],
});
