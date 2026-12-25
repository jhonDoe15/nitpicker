import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../../shared/test-support/scratch-trees.mts';
import { testOptions } from '../../../test-runners/test-support/test-options.mts';
import { TEST_CONSOLE_REPORT_PATH } from '../../reporting/test-report.mts';
import { runTestConsole } from './test-console.mts';

const tree = scratchTrees('test-console-');

describe('the console output of a test run', () => {
  it('keeps an entry that names no file', () => {
    const entries = [{ file: '', test: 'a', messages: ['console.log: hello'] }];
    const projectRoot = tree({ [TEST_CONSOLE_REPORT_PATH]: JSON.stringify({ entries }) });

    const findings = runTestConsole(testOptions({ projectRoot, analyzerName: 'test-console' }));

    expect(findings.map(({ path }) => path)).toEqual(['.']);
  });
});
