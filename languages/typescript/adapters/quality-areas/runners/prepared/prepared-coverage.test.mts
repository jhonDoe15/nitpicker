import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { testOptions } from '../../../test-runners/typed/test-options.mts';
import { COVERAGE_REPORT_PATH } from '../../reporting/source-files/coverage-report.mts';
import { runCoverage, runCrap } from '../tests.mts';

const projectRun = vi.hoisted(() => ({ calls: 0 }));

vi.mock('../../../test-runners/run-project-tests.mts', () => ({
  runProjectTests: () => {
    projectRun.calls += 1;
    return Promise.resolve({ failed: false, report: { numTotalTests: 0 }, runnerName: 'Vitest' });
  },
}));

const tree = scratchTrees('prepared-coverage-');
const output = { write: () => true };

const PROJECT = {
  'package.json': '{"name":"app","private":true}',
  'src/a.ts': 'export const a = 1;\n',
  'src/a.test.ts': "import { it } from 'vitest';\nit('runs', () => {});\n",
};

function optionsFor(snapshot: 'base' | 'head', preparedTestResults: string | undefined) {
  const project = tree(PROJECT);
  return testOptions({
    projectRoot: project,
    liveProjectRoot: project,
    snapshot,
    preparedTestResults,
  });
}

function recorded(report: object, coverage: object = {}): string {
  return tree({
    'results/test-report.json': JSON.stringify({ ...report, testResults: [] }),
    'results/coverage-final.json': JSON.stringify(coverage),
  });
}

const NEGATIVE_COUNT_ERROR = {
  rule: 'tool-error',
  identity: 'tool-error',
  classification: 'tool-error',
  path: 'src/a.ts',
  message:
    'The coverage report contains a negative branch count. Check the coverage provider and regenerate the report.',
};

function negativeCoverage(projectRoot: string): object {
  const file = path.join(projectRoot, 'src/a.ts');
  return { [file]: { b: { '0': [1, -1] }, branchMap: { '0': { loc: { start: { line: 1 } } } } } };
}

afterEach(() => {
  projectRun.calls = 0;
});

describe('coverage from test results recorded before the run', () => {
  it('reports the base tests as not run', async () => {
    const findings = await runCoverage(optionsFor('base', recorded({ numTotalTests: 1 })), output);

    expect(findings.map(({ rule }) => rule)).toEqual(['tests-not-run-on-base']);
    expect(projectRun.calls).toBe(0);
  });

  it('reports recorded results with no tests as no tests run', async () => {
    const options = optionsFor('head', path.join(recorded({}), 'results'));
    const findings = await runCoverage(options, output);

    expect(findings.map(({ rule }) => rule)).toEqual(['tests-not-run']);
    expect(existsSync(path.join(options.projectRoot, COVERAGE_REPORT_PATH))).toBe(false);
  });

  it('reads the coverage of recorded passing tests', async () => {
    const options = optionsFor('head', path.join(recorded({ numTotalTests: 1 }), 'results'));
    const findings = await runCoverage(options, output);

    expect(findings.filter(({ classification }) => classification === 'tool-error')).toEqual([]);
    expect(projectRun.calls).toBe(0);
  });

  it('reports negative branch counts as a tool error for coverage and CRAP', async () => {
    const options = optionsFor('head', undefined);
    const results = recorded({ numTotalTests: 1 }, negativeCoverage(options.projectRoot));
    const coverage = await runCoverage(
      { ...options, preparedTestResults: path.join(results, 'results') },
      output,
    );
    expect(coverage).toEqual([{ ...NEGATIVE_COUNT_ERROR, tool: options.analyzerName }]);
    expect(runCrap({ ...options, analyzerName: 'crap' })).toEqual([
      { ...NEGATIVE_COUNT_ERROR, tool: 'crap' },
    ]);
  });

  it('keeps no copy of a project test coverage report with negative branch counts', async () => {
    const options = optionsFor('head', '');
    const report = path.join(options.projectRoot, COVERAGE_REPORT_PATH);
    mkdirSync(path.dirname(report), { recursive: true });
    writeFileSync(report, JSON.stringify(negativeCoverage(options.projectRoot)));
    const kept = path.join(options.projectRoot, 'kept');

    const run = {
      failed: false,
      report: { numTotalTests: 1 },
      result: { status: 0, stdout: '', stderr: '' },
      runnerName: 'Vitest',
      runner: 'vitest',
      precedingCommands: [],
    };

    const findings = await runCoverage({ ...options, keepCoverageReport: kept }, output, () =>
      Promise.resolve(run),
    );

    expect(findings).toEqual([{ ...NEGATIVE_COUNT_ERROR, tool: options.analyzerName }]);
    expect(existsSync(kept)).toBe(false);
  });

  it('runs the project tests when no results are recorded', async () => {
    const findings = await runCoverage(optionsFor('head', ''), output);

    expect(findings.map(({ rule }) => rule)).toEqual(['tests-not-run']);
    expect(projectRun.calls).toBe(1);
  });
});

describe('CRAP without a coverage report', () => {
  it.each([
    ['base', 'results', 'because the base tests were not run'],
    ['base', '', 'because the project tests fail'],
    ['base', undefined, 'because the project tests fail'],
    ['head', 'results', 'because the project tests fail'],
  ] as const)(
    'explains the skip for the %s snapshot with results %j',
    (snapshot, prepared, reason) => {
      const findings = runCrap(optionsFor(snapshot, prepared));

      expect(findings.map(({ rule, message }) => [rule, message])).toEqual([
        ['tests-failed-skipped', expect.stringContaining(reason)],
      ]);
    },
  );
});
