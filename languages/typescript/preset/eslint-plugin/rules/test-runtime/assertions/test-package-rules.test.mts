import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../../../../shared/head-policy.mts';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule as approvedHarness } from '../processes/integration-test-uses-approved-harness.mts';
import { isExemptPath } from './test-must-use-production-runtime.mts';

const folder = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-test-package-')));
const policy = path.join(folder, 'policy.json');
const project = process.cwd();

beforeAll(() => {
  writeFileSync(policy, JSON.stringify({ layout: { sourceRoots: ['.'], testRoots: ['.'] } }));
});

beforeEach(() => {
  vi.stubEnv(HEAD_POLICY_ENV, policy);
});

afterEach(() => {
  vi.unstubAllEnvs();
});

afterAll(() => {
  rmSync(folder, { recursive: true, force: true });
});

describe('a package that is tests as a whole', () => {
  it('exempts every test from running production code', () => {
    const test = path.join(project, 'unit', 'a.test.ts');

    expect(isExemptPath({ cwd: project, options: [{}] }, test)).toBe(true);
  });
});

describe('a project with production code', () => {
  it('exempts support files, contract tests and end-to-end tests only', () => {
    const own = path.join(folder, 'own.json');
    writeFileSync(own, JSON.stringify({ layout: {} }));
    vi.stubEnv(HEAD_POLICY_ENV, own);
    const files = ['src/a.ts', 'test/contract/a.test.ts', 'e2e/a.test.ts', 'src/a.test.ts'];

    const exempt = files.map((file) =>
      isExemptPath({ cwd: project, options: [{}] }, path.join(project, file)),
    );

    expect(exempt).toEqual([true, true, true, false]);
  });
});

typescriptRuleTester().run(
  'integration-test-uses-approved-harness: in a test package',
  approvedHarness,
  {
    valid: [{ code: "import { x } from './x';", filename: path.join(project, 'unit/a.test.ts') }],
    invalid: [
      {
        code: "import { x } from './x';",
        filename: path.join(project, 'integration/a.test.ts'),
        errors: [{ messageId: 'missingHarness' }],
      },
    ],
  },
);
