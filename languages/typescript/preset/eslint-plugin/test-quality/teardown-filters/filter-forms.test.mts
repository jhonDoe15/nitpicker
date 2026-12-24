import { rule } from './no-undefined-orm-filter.mts';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';

const tester = typescriptRuleTester();
const lines = (...parts: string[]) => parts.join('\n');
const DECLARED = 'let id: string;';
const SEEDED = 'beforeAll(async () => { id = await seed(); });';
const DELETED = 'await db.a.deleteMany({ where: { id } });';
const teardown = (...body: string[]) => lines('afterAll(async () => {', ...body, '});');
const suite = (name: string, ...body: string[]) =>
  lines(`describe('${name}', () => {`, ...body, '});');
const flagged = (...parts: string[]) => ({
  code: lines(...parts),
  errors: [{ messageId: 'unsetFilter', data: { name: 'id', method: 'deleteMany' } }],
});

tester.run('no-undefined-orm-filter reads the filter', rule, {
  valid: [
    lines(DECLARED, SEEDED, teardown('await db.a.deleteMany({ data: { id } });')),
    lines(DECLARED, SEEDED, teardown('await db.a.deleteMany({ where: filters });')),
    lines(DECLARED, SEEDED, teardown('await db.a.deleteMany({ where: { id: unknownId } });')),
    lines(
      DECLARED,
      SEEDED,
      teardown('let where = { id };', 'where = narrowed();', 'await db.a.deleteMany({ where });'),
    ),
    lines(
      DECLARED,
      SEEDED,
      teardown('for (const where of filters) {', 'await db.a.deleteMany({ where });', '}'),
    ),
  ],
  invalid: [
    flagged(DECLARED, SEEDED, teardown('await db.a.deleteMany({ limit: 5, where: { id } });')),
    flagged(DECLARED, SEEDED, teardown('await db.a.deleteMany({ where: { ...base, id } });')),
  ],
});

tester.run('no-undefined-orm-filter reads a condition about something else', rule, {
  valid: [],
  invalid: [
    flagged(DECLARED, SEEDED, teardown(`if (enabled) { ${DELETED} }`)),
    flagged(DECLARED, SEEDED, teardown(`while (busy()) { ${DELETED} }`)),
    flagged(DECLARED, SEEDED, teardown(`enabled && (${DELETED.slice(0, -1)});`)),
    flagged(DECLARED, SEEDED, teardown(`enabled ? ${DELETED.slice(0, -1)} : undefined;`)),
  ],
});

tester.run('no-undefined-orm-filter follows the suite that sets the value', rule, {
  valid: [suite('outer', DECLARED, SEEDED, suite('inner', teardown(DELETED)))],
  invalid: [
    flagged(DECLARED, suite('first', SEEDED), suite('second', teardown(DELETED))),
    flagged(suite('only', DECLARED, SEEDED, teardown(DELETED))),
    flagged(
      DECLARED,
      'beforeAll(async () => { try { id = await seed(); } catch { report(); } });',
      suite('x', teardown(DELETED)),
    ),
  ],
});
