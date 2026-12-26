import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { testOptions } from '../../test-runners/test-support/test-options.mts';
import { COVERAGE_REPORT_PATH } from '../reporting/source-files/coverage-report.mts';
import { runCoverage } from './tests.mts';

const tree = scratchTrees('keep-coverage-');
const output = { write: () => true };

const passed = () =>
  Promise.resolve({
    failed: false,
    report: { numTotalTests: 1, testResults: [] },
    result: { status: 0, stdout: '', stderr: '' },
    runnerName: 'Vitest',
    runner: 'vitest',
    precedingCommands: [],
  });

async function kept(files: Readonly<Record<string, string>>, directory: string | undefined) {
  const projectRoot = tree({ 'package.json': '{}', ...files });
  await runCoverage(
    testOptions({ projectRoot, liveProjectRoot: projectRoot, keepCoverageReport: directory }),
    output,
    passed,
  );
}

describe('the coverage report kept after a passing run', () => {
  it('is copied under the snapshot name', async () => {
    const directory = path.join(tree({}), 'kept');

    await kept({ [COVERAGE_REPORT_PATH]: '{}' }, directory);

    expect(readFileSync(path.join(directory, 'head-coverage-final.json'), 'utf8')).toBe('{}');
  });

  it('is left alone without a folder', async () => {
    const directory = path.join(tree({}), 'kept');

    await kept({ [COVERAGE_REPORT_PATH]: '{}' }, '');
    await kept({ [COVERAGE_REPORT_PATH]: '{}' }, undefined);

    expect(existsSync(directory)).toBe(false);
  });
});
