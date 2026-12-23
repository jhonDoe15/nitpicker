import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../shared/values/readers.mts';
import {
  useCleanProjects,
  metricValue,
  runSnapshot,
  viewFindings,
} from '../../../typescript/preset/clean-projects/test-support/clean-project.mts';

const FIXTURE_TIMEOUT_MS = 180_000;
function plantedOutput(root: string): string {
  return [
    '',
    'Quality snapshot summary',
    '✖ 1 enforceable finding',
    '  by label: performance 1 · tests 1 (focus with --label <label>)',
    '  eslint-lint/nitpicker/no-unused-dom-environment: This test file runs with jsdom, which the Mocha `require` setup (.mocharc or the test script) registers for every test file through `global-jsdom/register`, but never uses the DOM. Remove `global-jsdom/register` from the Mocha `require` setup (.mocharc or the test script), then import it at the top of the test files that use the DOM, or move those files to a separate Mocha run that registers it. An exception fits only when the file uses the DOM in a way nitpicker cannot see.',
    '    test/greet.js:1:1',
    '    If this is intended, add {"rule":"nitpicker/no-unused-dom-environment","paths":["test/greet.js"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
    'By analyzer:',
    '  eslint-lint: 1 enforceable, 0 descriptive',
    'Ran only: eslint-lint. Run nitpicker without --analyzer before you finish.',
    `Full diagnostics: ${root}/reports/snapshot/report.txt`,
    '',
  ].join('\n');
}
const NON_DOM_TEST = `import assert from 'node:assert/strict';
import { describe, it } from 'mocha';
import { greet } from '../src/main/features/greeting/domain/greet.js';

describe('greet', () => {
  it('names an empty name', () => {
    assert.deepEqual(greet('  '), { kind: 'empty-name' });
  });
});
`;

describe('JavaScript projects tested without Vitest', () => {
  const cleanProjects = useCleanProjects(process.env);

  function createProject(fixture: string, files: Readonly<Record<string, string>> = {}): string {
    const fixtureRoot = path.join(import.meta.dirname, '../fixtures', fixture);
    return cleanProjects.createProject({ fixtureRoot, name: fixture, files });
  }

  it.each(['node-test-clean', 'mocha-dom-clean'])(
    'runs every test file of $fixture and reports no enforceable finding',
    async (fixture) => {
      const { exitCode, stderrText, summary, findings, ...run } = await runSnapshot(
        createProject(fixture),
      );

      expect(stderrText).toBe('');
      expect(
        viewFindings(findings).filter(({ classification }) => classification === 'enforceable'),
      ).toEqual([]);
      expect(run.toolErrors).toEqual([]);
      expect(fieldOf(summary, 'overallStatus')).toBe('clean');
      expect(metricValue(findings, 'coverage', 'test-count')).toBe(2);
      expect(metricValue(findings, 'test-runtime', 'summary:analyzedTests')).toBe(2);
      expect(exitCode).toBe(0);
    },
    FIXTURE_TIMEOUT_MS,
  );

  it(
    'reports a Mocha test that never uses the DOM the setup registers',
    async () => {
      const root = createProject('mocha-dom-clean', { 'test/greet.js': NON_DOM_TEST });

      const { exitCode, stdoutText } = await runSnapshot(root, ['--analyzer', 'eslint-lint']);

      expect(stdoutText).toBe(plantedOutput(root));
      expect(exitCode).toBe(1);
    },
    FIXTURE_TIMEOUT_MS,
  );
});
