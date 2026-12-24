import { describe, expect, it } from 'vitest';
import { clearReports, linePieces } from '../../../reporting/reporters.mts';
import { metricChange } from '../../../reporting/console/metric-values.mts';
import { snapshotToolLines } from '../../../reporting/console/snapshot-tools.mts';
import { failingHeadTests } from '../../../reporting/failing-tests/failing-tests.mts';
import { helpLinkedEntries } from '../../../reporting/report-model.mts';
import { namedReports, namedToolErrors } from '../../../snapshot-root/snapshot-root.mts';
import { TESTS_FAILED_RULE } from '../../../../../shared/rules/finding-parts.mts';

describe('lines of a report file', () => {
  it('writes an absent line as empty and other values as JSON', () => {
    expect([...linePieces([undefined, 'a', 1])]).toStrictEqual(['\n', 'a\n', '1\n']);
  });

  it('refuses a report file outside the output folder', () => {
    expect(() => {
      clearReports('/output', ['../a']);
    }).toThrow(new Error('Report file ../a is outside /output'));
  });
});

describe('report values', () => {
  it('shows a metric written with an exponent with every decimal', () => {
    expect(metricChange({ baseValue: 1e-7, headValue: 2e-7, delta: 1e-7 })).toBe(
      '1e-7 -> 2e-7 (+0.000000100000)',
    );
  });

  it('names the failure that skipped an analyzer', () => {
    const tools = [{ name: 'crap', enforceable: 0, descriptive: 0, skippedBecause: 'coverage' }];

    expect(snapshotToolLines(tools)).toStrictEqual([
      'By analyzer:',
      '  crap: 0 enforceable, 0 descriptive skipped (coverage failed)',
    ]);
  });

  it('counts a failed test run without a snapshot as the head', () => {
    const errors = [{ rule: TESTS_FAILED_RULE }, { rule: TESTS_FAILED_RULE, snapshot: 'base' }];

    expect(failingHeadTests(errors)).toStrictEqual([{ rule: TESTS_FAILED_RULE }]);
  });

  it('adds no help link to an entry without a rule', () => {
    expect([...helpLinkedEntries([{ tool: 't' }])]).toStrictEqual([{ tool: 't' }]);
  });
});

describe('names under a snapshot folder', () => {
  const root = { projectRoot: '/work/app', snapshot: 'head' };

  it('leaves a tool error without a message and a report without findings', () => {
    const reports = new Map();
    reports.set('a', {});

    expect(namedToolErrors([{ tool: 't' }], root)).toStrictEqual([
      { tool: 't', message: undefined },
    ]);
    expect(namedReports(reports, root)).toStrictEqual(reports);
  });
});
