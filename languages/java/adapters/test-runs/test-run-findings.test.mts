import { describe, expect, it } from 'vitest';
import { testRunFindings } from './test-run-findings.mts';

describe('testRunFindings', () => {
  it('judges no test run in a quick check, which runs no tests', () => {
    const roots = { reportRoot: 'absent', projectRoot: 'absent', testRoots: ['src/test/java'] };

    const context = {
      quick: true,
      testTimes: { modulePath: undefined },
      testConsole: {},
      manifest: {},
    };
    expect(testRunFindings(context, roots)).toEqual([]);
  });
});
