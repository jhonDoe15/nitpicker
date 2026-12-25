import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import path from 'node:path';
import { testOptions } from '../../test-runners/test-support/test-options.mts';
import type { TestReport } from '../../test-runners/typed/runner-types.mts';
import { coverageFailureFindings, formatTestFailures, readTestReport } from './test-report.mts';

const tree = scratchTrees('test-report-');
const RESULT = { status: 1, stdout: '', stderr: '' };

function headline(count: string): string {
  return `${count}; coverage, CRAP and mutation were skipped. Fix the tests and rerun:`;
}

function format(report: TestReport | undefined, snapshot?: 'base'): string {
  return formatTestFailures(report, '/p', { runnerName: 'Jest', snapshot });
}

describe('the report of a failed test run', () => {
  it('is read from a file, and a missing one says why', () => {
    const file = path.join(tree({ 'report.json': '{"a":1}' }), 'report.json');
    const context = { runnerName: 'Jest', snapshot: 'head' };

    expect(readTestReport(file, RESULT, context)).toEqual({ a: 1 });
    expect(() => readTestReport(`${file}.absent`, RESULT, context)).toThrow(
      `Jest exited 1 without a readable test report: ENOENT: no such file or directory, open '${file}.absent'`,
    );
  });

  it('says that it named no test when it lists none', () => {
    expect(
      [undefined, { numFailedTests: 0 }, { testResults: [{ name: '/p/a.test.ts' }] }].map(
        (report) => format(report),
      ),
    ).toEqual(
      Array.from(
        { length: 3 },
        () =>
          '0 tests fail; coverage, CRAP and mutation were skipped. Fix the tests and rerun; the report named no test.',
      ),
    );
  });

  it('names a test by its title, or as unknown, and leaves out an empty message', () => {
    const report = {
      testResults: [
        {
          name: '/p/a.test.ts',
          assertionResults: [{ status: 'failed', title: 'adds' }, { status: 'failed' }],
        },
      ],
    };

    expect(format(report).split('\n')).toEqual([
      headline('2 tests fail'),
      '  a.test.ts > adds',
      '  a.test.ts > <unknown test>',
    ]);
    expect(format(report, 'base')).toBe(
      'Tests fail on the base:\n  a.test.ts > adds\n  a.test.ts > <unknown test>',
    );
  });

  it('blames an unhandled error without a test file on the project root', () => {
    const [finding] = coverageFailureFindings(testOptions({ projectRoot: '/p' }), {
      report: {},
      result: { ...RESULT, stderr: '⎯⎯ Unhandled Error ⎯⎯\nboom\n' },
      runnerName: 'Vitest',
      precedingCommands: [],
    });

    expect([finding?.path, finding?.rule]).toEqual(['.', 'tests-not-run']);
  });
});
