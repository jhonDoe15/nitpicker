import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { keptNeedles } from '../test-support/reports.mts';

const RULE = 'vitest/no-standalone-expect';
const root = mkdtempSync(path.join(tmpdir(), 'standalone-expect-'));
mkdirSync(path.join(root, 'src'));
writeFileSync(
  path.join(root, 'src/fixtures.ts'),
  `import { test as base } from 'vitest';
export const dbTest = base.extend<{ db: Db }>({ db: async ({}, use) => { await use(new Db()); } });
export const plain = makeRunner();
`,
);

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('no-standalone-expect with project test wrappers', () => {
  it('drops expect inside extended tests, aliases and it.<alias> calls', () => {
    const source = `import { test } from './fixtures';
import { dbTest } from './fixtures';
import { it } from 'vitest';
test('creates', ({ db }) => { expect(db.create()).toBeDefined(); });
dbTest('reads', ({ db }) => { expect(db.read()).toBeDefined(); });
const itIfDocker = process.env.DOCKER ? it : it.skip;
itIfDocker('runs', () => { expect(1).toBe(1); });
const local = it.extend({});
local('local', () => { expect(2).toBe(2); });
it.isKnownFlake('flaky', () => { expect(3).toBe(3); });
`;
    const reports = [
      { needle: 'expect(db.create())' },
      { needle: 'expect(db.read())' },
      { needle: 'expect(1)' },
      { needle: 'expect(2)' },
      { needle: 'expect(3)' },
    ];
    expect(keptNeedles('src/users.test.ts', source, RULE, reports, root)).toStrictEqual([]);
  });

  it('keeps helpers, describe bodies and unrelated callbacks', () => {
    const source = `import { plain } from './fixtures';
import { test } from 'vitest';
function check() { expect(1).toBe(1); }
describe('suite', () => { expect(2).toBe(2); });
plain('x', () => { expect(3).toBe(3); });
const other = helper.extend({});
other('y', () => { expect(4).toBe(4); });
test('z', () => { expect(5).toBe(5); });
test.describe('group', () => { expect(6).toBe(6); });
function setup() { const run = test.skip; return run; }
function check(run: Runner) { run('a', () => { expect(7).toBe(7); }); }
const maybe = helper ?? test;
maybe('b', () => { expect(8).toBe(8); });
`;
    const reports = [
      { needle: 'expect(1)' },
      { needle: 'expect(2)' },
      { needle: 'expect(3)' },
      { needle: 'expect(4)' },
      { needle: 'expect(5)' },
      { needle: 'expect(6)' },
      { needle: 'expect(7)' },
      { needle: 'expect(8)' },
    ];
    expect(keptNeedles('src/users.test.ts', source, RULE, reports, root)).toHaveLength(8);
  });

  it('keeps expect calls whose runner cannot be traced to a test', () => {
    const source = `import { shared } from 'other-package';
const wrapped = makeRunner().extend({});
wrapped('a', () => { expect(1).toBe(1); });
makeRunner().skip('b', () => { expect(2).toBe(2); });
getRunner()('c', () => { expect(3).toBe(3); });
expect(4).toBe(4);
shared('d', () => { expect(5).toBe(5); });
function wrap() { unknownAlias('e', () => { expect(6).toBe(6); }); }
`;
    const reports = [1, 2, 3, 4, 5, 6].map((index) => ({ needle: `expect(${String(index)})` }));
    expect(keptNeedles('src/users.test.ts', source, RULE, reports, root)).toHaveLength(6);
  });
});
