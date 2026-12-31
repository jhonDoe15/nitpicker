import { mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, beforeAll, beforeEach, vi } from 'vitest';
import { HEAD_POLICY_ENV } from '../../../../../../../shared/head-policy.mts';
import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';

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

typescriptRuleTester().run('integration-test-uses-approved-harness: in a test package', {
  valid: [{ code: "import { x } from './x';", filename: path.join(project, 'unit/a.test.ts') }],
  invalid: [
    {
      code: "import { x } from './x';",
      filename: path.join(project, 'integration/a.test.ts'),
      errors: [{ messageId: 'missingHarness' }],
    },
  ],
});
