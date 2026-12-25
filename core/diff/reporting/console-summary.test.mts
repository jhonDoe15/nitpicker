import { describe, expect, it } from 'vitest';
import { renderConsoleSummary } from './summary.mts';
import type { ReportEntry } from '../../../shared/values/findings.mts';
import { textOf } from '../../../shared/values/readers.mts';
import { bareReport } from './test-support/bare-report.mts';
import {
  TROUBLESHOOTING_ANCHORS,
  troubleshootingUrl,
} from '../../../shared/messages/troubleshooting.mts';

function summaryOf(
  parts: {
    readonly newFindings: readonly ReportEntry[];
    readonly toolErrors: readonly ReportEntry[];
  },
  options: { readonly color: boolean; readonly details?: true },
): string {
  return renderConsoleSummary(bareReport(parts), { ...options, details: options.details === true });
}

const HELP_LINE = `Help with tool errors: ${textOf(troubleshootingUrl(TROUBLESHOOTING_ANCHORS.exitCode2))}`;

const CROPPED_TYPE_ERROR = [
  "error TS2688: Cannot find type definition file for 'node'.",
  'at run (stryker.js:1) at run (stryker.js:1) at run (stryker.js:1) at run (stryker.js:1)',
  'at run (stryker.js:1) at run (stryker.js:1) at run (stryker.js:1) at run (stryker.js:1)',
  'at run (stryker.js:1) at run (stryker.js:1) at run (stryker.js:1)… (full text in the diagnostics file)',
].join(' ');

describe('renderConsoleSummary', () => {
  const stackTrace = '  at run (stryker.js:1)\n'.repeat(50);
  const crash = (snapshot: string): ReportEntry => ({
    tool: 'mutation',
    snapshot,
    message: `Stryker crashed\n${stackTrace}error TS2688: Cannot find type definition file for 'node'.\n${stackTrace}`,
  });
  it('labels each tool error with its snapshot and shows the error line, not the stack', () => {
    const summary = summaryOf(
      { newFindings: [], toolErrors: [crash('head'), crash('base')] },
      { color: false },
    );

    expect(summary).toEqual(
      [
        '',
        'Quality gate summary',
        'No new enforceable violations, but the run is incomplete:',
        '✖ 2 tool errors (1 distinct)',
        `  mutation (base and head): ${CROPPED_TYPE_ERROR}`,
        HELP_LINE,
        'Full diagnostics: reports/quality/diff/combined/report.txt',
        '',
      ].join('\n'),
    );
    expect(summary).not.toContain('✓');
  });
  it('adds no help line when every tool error links its fix', () => {
    const summary = summaryOf(
      {
        newFindings: [],
        toolErrors: [
          {
            tool: 'coverage',
            snapshot: 'head',
            message: `coverage timed out. See ${textOf(troubleshootingUrl(TROUBLESHOOTING_ANCHORS.analyzerTimeout))}`,
          },
        ],
      },
      { color: false },
    );

    expect(summary).toBe(
      [
        '',
        'Quality gate summary',
        'No new enforceable violations, but the run is incomplete:',
        '✖ 1 tool error',
        `  coverage (head): coverage timed out. See ${textOf(troubleshootingUrl(TROUBLESHOOTING_ANCHORS.analyzerTimeout))}`,
        'Full diagnostics: reports/quality/diff/combined/report.txt',
        '',
      ].join('\n'),
    );
  });
  it('keeps the green line when there are no violations and no tool errors', () => {
    const summary = summaryOf({ newFindings: [], toolErrors: [] }, { color: false });

    expect(summary).toEqual(
      '\nQuality gate summary\n✓ No new enforceable violations\nFull diagnostics: reports/quality/diff/combined/report.txt\n',
    );
  });
  it('lists the failing tests once and drops the skipped analyzers that repeat the cause', () => {
    const testsFailed = (tool: string, rule: string, message: string): ReportEntry => ({
      tool,
      snapshot: 'head',
      rule,
      message,
    });
    const summary = summaryOf(
      {
        newFindings: [],
        toolErrors: [
          testsFailed(
            'coverage',
            'tests-failed',
            '1 test fails; coverage, CRAP and mutation were skipped. Fix the tests and rerun:\n  test/a.test.ts > adds: expected 1 to be 2',
          ),
          testsFailed(
            'mutation',
            'tests-failed-skipped',
            'mutation skipped: tests fail (see coverage findings)',
          ),
        ],
      },
      { color: false },
    );

    expect(summary).toBe(
      [
        '',
        'Quality gate summary',
        '✖ 1 test fails; coverage, CRAP and mutation were skipped. Fix the tests and rerun:',
        '  test/a.test.ts > adds: expected 1 to be 2',
        'No new enforceable violations in the checks that ran.',
        'Full diagnostics: reports/quality/diff/combined/report.txt',
        '',
      ].join('\n'),
    );
    expect(summary).not.toContain('mutation (head)');
  });
  it('shows a skipped analyzer when nothing else names the failing tests', () => {
    const summary = summaryOf(
      {
        newFindings: [],
        toolErrors: [
          {
            tool: 'mutation',
            snapshot: 'head',
            rule: 'tests-failed-skipped',
            message: 'mutation skipped: tests fail (see coverage findings)',
          },
        ],
      },
      { color: false },
    );

    expect(summary).toBe(
      [
        '',
        'Quality gate summary',
        'No new enforceable violations, but the run is incomplete:',
        '✖ 1 tool error',
        '  mutation (head): mutation skipped: tests fail (see coverage findings)',
        HELP_LINE,
        'Full diagnostics: reports/quality/diff/combined/report.txt',
        '',
      ].join('\n'),
    );
  });
  it('shows a mutation run skipped by a type error as one line', () => {
    const summary = summaryOf(
      {
        newFindings: [],
        toolErrors: [
          {
            tool: 'mutation',
            snapshot: 'head',
            rule: 'typecheck-failed-skipped',
            message:
              'mutation skipped: the change does not type-check (see typescript-typecheck findings)',
          },
        ],
      },
      { color: false },
    );

    expect(summary).toBe(
      [
        '',
        'Quality gate summary',
        'No new enforceable violations, but the run is incomplete:',
        '✖ 1 tool error',
        '  mutation (head): mutation skipped: the change does not type-check (see typescript-typecheck findings)',
        HELP_LINE,
        'Full diagnostics: reports/quality/diff/combined/report.txt',
        '',
      ].join('\n'),
    );
  });
  describe('repeated findings of one rule in one file', () => {
    const finding = (line: number, message = 'Variable is mutable.'): ReportEntry => ({
      tool: 'eslint-lint',
      rule: 'functional/prefer-immutable-types',
      path: 'src/main/a.ts',
      message,
      classification: 'enforceable',
      location: { line },
    });
    const report = {
      newFindings: [finding(26), finding(9), finding(11), finding(12, 'Parameter is mutable.')],
      toolErrors: [],
    };

    it('prints one line per message with all its lines', () => {
      const summary = summaryOf(report, { color: false });

      expect(summary).toBe(
        [
          '',
          'Quality gate summary',
          '✖ 4 new enforceable violations',
          '  src/main/a.ts',
          '    lines 9, 11, 26: Variable is mutable. [eslint-lint/functional/prefer-immutable-types]',
          '    line 12: Parameter is mutable. [eslint-lint/functional/prefer-immutable-types]',
          'Full diagnostics: reports/quality/diff/combined/report.txt',
          '',
        ].join('\n'),
      );
    });
    it('collapses only exact repeats with --details', () => {
      const summary = summaryOf(report, { color: false, details: true });

      expect(summary).toBe(
        [
          '',
          'Quality gate summary',
          '✖ 4 new enforceable violations',
          '  eslint-lint/functional/prefer-immutable-types src/main/a.ts (3 times, lines 9, 11, 26)',
          '    Variable is mutable.',
          '  eslint-lint/functional/prefer-immutable-types src/main/a.ts:12',
          '    Parameter is mutable.',
          'Full diagnostics: reports/quality/diff/combined/report.txt',
          '',
        ].join('\n'),
      );
      expect(summary.match(/Variable is mutable\./g)).toHaveLength(1);
    });
  });
});
