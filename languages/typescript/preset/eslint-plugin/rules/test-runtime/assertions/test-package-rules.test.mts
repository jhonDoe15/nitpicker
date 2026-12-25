import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../../../../shared/head-policy.mts';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule as approvedHarness } from '../processes/integration-test-uses-approved-harness.mts';
import { resolvesToPackageProduction } from './production-targets/package-production.mts';
import { isExemptPath } from './test-must-use-production-runtime.mts';

const repository = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-test-package-')));
const testPackage = path.join(repository, 'test');
const policy = path.join(repository, 'policy.json');

function write(file: string, text: string): void {
  mkdirSync(path.dirname(path.join(repository, file)), { recursive: true });
  writeFileSync(path.join(repository, file), text);
}

beforeAll(() => {
  write('policy.json', JSON.stringify({ layout: { sourceRoots: ['.'], testRoots: ['.'] } }));
  write('app/package.json', '{"name":"app"}');
  write('app/src/a.ts', 'export const a = 1;\n');
  write('app/test/setup.ts', 'export const setup = 1;\n');
  write('test/package.json', '{"name":"test"}');
  write('test/helper.ts', 'export const helper = 1;\n');
});

beforeEach(() => {
  vi.stubEnv(HEAD_POLICY_ENV, policy);
  vi.spyOn(process, 'cwd').mockReturnValue(testPackage);
});

afterAll(() => {
  rmSync(repository, { recursive: true, force: true });
});

describe('production code seen from a package that is a test folder', () => {
  const testFile = path.join(testPackage, 'a.test.ts');

  it('is the source of a sibling package and nothing of its own', () => {
    expect(
      ['../app/src/a.ts', '../app/test/setup.ts', './helper.ts'].map((source) =>
        resolvesToPackageProduction(testFile, source),
      ),
    ).toEqual([true, false, false]);
  });

  it('exempts the contract tests of the package unless the pattern is set', () => {
    const contract = path.join(testPackage, 'contract', 'a.test.ts');

    expect(
      [[{}], [{ exemptPattern: 'never' }]].map((options) =>
        isExemptPath({ cwd: testPackage, options }, contract),
      ),
    ).toEqual([true, false]);
  });
});

const lintedProject = process.cwd();

typescriptRuleTester().run('approved harness in a test package', approvedHarness, {
  valid: [
    { code: "import { x } from './x';", filename: path.join(lintedProject, 'unit/a.test.ts') },
  ],
  invalid: [
    {
      code: "import { x } from './x';",
      filename: path.join(lintedProject, 'integration/a.test.ts'),
      errors: [{ messageId: 'missingHarness' }],
    },
  ],
});
