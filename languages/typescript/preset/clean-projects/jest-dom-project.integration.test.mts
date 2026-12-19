import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { detectedVersion } from '../dependency-versions/detected-version.mts';
import {
  metricValue,
  runSnapshot,
  useCleanProjects,
  viewFindings,
} from './test-support/clean-project.mts';

const fixtureRoot = path.join(import.meta.dirname, '../fixtures/jest-dom-clean');
const FIXTURE_TIMEOUT_MS = 180_000;
const PLANTED_TEST = 'src/main/features/greeting/__tests__/sum.tsx';
const plantedOutput = (root: string): string =>
  [
    `Detected react ${detectedVersion(root, 'react')?.version ?? ''} (installed)`,
    '',
    'Quality snapshot summary',
    '✖ 2 enforceable findings',
    '  by label: performance 1 · tests 2 (focus with --label <label>)',
    '  eslint-lint/nitpicker/no-unused-dom-environment: This test file runs in jsdom, the project default, but never uses the DOM. Add `/** @jest-environment node */` here, or default to node and add `/** @jest-environment jsdom */` to DOM tests. An exception fits only when the file uses the DOM in a way nitpicker cannot see.',
    `    ${PLANTED_TEST}:1:1`,
    `    If this is intended, add {"rule":"nitpicker/no-unused-dom-environment","paths":["${PLANTED_TEST}"],"reason":"..."} to "exceptions" in nitpicker.config.json.`,
    '  eslint-lint/nitpicker/test-must-use-production-runtime: This test imports no production code at runtime (only types, libraries, or helpers that import none). Import the code under test from the source root, directly or through a helper such as a render function that imports it. Shared helpers belong in a file Jest does not run as a test: not named *.test.* or *.spec.*, not under __tests__, and outside the testMatch or testRegex of the Jest config.',
    `    ${PLANTED_TEST}:1:1`,
    `    If this is intended, add {"rule":"nitpicker/test-must-use-production-runtime","paths":["${PLANTED_TEST}"],"reason":"..."} to "exceptions" in nitpicker.config.json.`,
    'By analyzer:',
    '  eslint-lint: 2 enforceable, 0 descriptive',
    'Ran only: eslint-lint. Run nitpicker without --analyzer before you finish.',
    `Full diagnostics: ${root}/reports/snapshot/report.txt`,
    '',
  ].join('\n');

describe('a Jest and React Testing Library project with __tests__ folders', () => {
  const { createProject: createFixtureProject } = useCleanProjects(process.env);

  function createProject(files: Readonly<Record<string, string>> = {}): string {
    return createFixtureProject({ fixtureRoot, name: 'jest-dom', files });
  }

  it(
    'passes `nitpicker --all` and runs the test files Jest finds through its config',
    async () => {
      const { exitCode, stderrText, summary, toolErrors, findings } =
        await runSnapshot(createProject());

      expect(stderrText).toBe('');
      expect(
        viewFindings(findings).filter(({ classification }) => classification === 'enforceable'),
      ).toEqual([]);
      expect(toolErrors).toEqual([]);
      expect(fieldOf(summary, 'overallStatus')).toBe('clean');
      expect(metricValue(findings, 'coverage', 'test-count')).toBe(3);
      expect(metricValue(findings, 'test-runtime', 'summary:analyzedTests')).toBe(2);
      expect(exitCode).toBe(0);
    },
    FIXTURE_TIMEOUT_MS,
  );

  it(
    'treats a __tests__ file without a test suffix as a jsdom test file',
    async () => {
      const root = createProject({
        [PLANTED_TEST]: [
          'function sum(left: number, right: number): number {',
          '  return left + right;',
          '}',
          '',
          "it('adds two numbers', () => {",
          '  expect(sum(1, 2)).toBe(3);',
          '});',
          '',
        ].join('\n'),
      });

      const { exitCode, stdoutText } = await runSnapshot(root, ['--analyzer', 'eslint-lint']);

      expect(stdoutText).toBe(plantedOutput(root));
      expect(exitCode).toBe(1);
    },
    FIXTURE_TIMEOUT_MS,
  );
});
