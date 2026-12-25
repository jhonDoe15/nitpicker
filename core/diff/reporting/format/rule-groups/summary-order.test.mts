import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { renderConsoleSummary } from '../../summary.mts';
import { areaOf } from './finding-areas.mts';
import { bareReport } from '../../test-support/bare-report.mts';
import { entriesOf } from '../../../../../shared/values/findings.mts';
import type { ReportEntry } from '../../../../../shared/values/findings.mts';
import { parseJson } from '../../../../../shared/values/readers.mts';
import { GO_LINTER_TOOLS } from '../../../../../languages/go/catalog/go-config.mts';

const SAMPLE = entriesOf(
  parseJson(
    readFileSync(
      path.join(import.meta.dirname, 'fixtures/typescript-change-findings.json'),
      'utf8',
    ),
  ),
);

type Entry = Readonly<Record<string, unknown>>;

type FindingSpec = {
  readonly tool: string;
  readonly rule: string;
  readonly file: string;
  readonly line?: number | undefined;
  readonly column?: number;
  readonly message: string;
  readonly entry?: Entry | undefined;
  readonly list?: string;
};

function route(entry: Entry, list = 'exceptions'): string {
  return `If this is intended, add ${JSON.stringify({ ...entry, reason: '...' })} to "${list}" in nitpicker.config.json.`;
}

function finding({
  tool,
  rule,
  file,
  line,
  column,
  message,
  entry,
  list,
}: FindingSpec): ReportEntry {
  return {
    tool,
    rule,
    path: file,
    message: entry === undefined ? message : `${message} ${route(entry, list)}`,
    classification: 'enforceable',
    ...(line === undefined
      ? {}
      : { location: { line, ...(column === undefined ? {} : { column }) } }),
  };
}

function summaryLines(
  newFindings: readonly ReportEntry[],
  options: { readonly held?: readonly ReportEntry[]; readonly details?: true } = {},
): string[] {
  return renderConsoleSummary(bareReport({ newFindings, unchangedFindings: options.held ?? [] }), {
    color: false,
    details: options.details === true,
  }).split('\n');
}

describe('console summary of a change', () => {
  it('prints a sample change in well under half the bytes of the full messages', () => {
    const compact = renderConsoleSummary(bareReport({ newFindings: SAMPLE }), {
      color: false,
      details: false,
    });
    const full = renderConsoleSummary(bareReport({ newFindings: SAMPLE }), {
      color: false,
      details: true,
    });
    const lines = compact.split('\n');

    expect(compact.length).toBeLessThan(full.length * 0.5);
    expect(lines.slice(0, 4)).toEqual([
      '',
      'Quality gate summary',
      '✖ 65 new enforceable violations',
      '  by area: lint 25 · structure 1 · coverage 3 · crap 1 · mutation 35',
    ]);
    expect(compact.match(/If this is intended/gu)).toHaveLength(1);
  });

  it('orders files by their first finding: targeted rules by label, then broad rules, then style', () => {
    const mutant = finding({
      tool: 'pit',
      rule: 'mutant-survived',
      file: 'src/main/java/demo/A.java',
      line: 1,
      message: 'Survived. Add an assertion that would.',
    });
    const format = finding({
      tool: 'google-java-format',
      rule: 'format',
      file: 'src/main/java/demo/D.java',
      message: 'Format it.',
    });
    const unused = finding({
      tool: 'pmd',
      rule: 'UnusedPrivateField',
      file: 'src/main/java/demo/C.java',
      line: 4,
      message: 'Remove the field.',
    });
    const leak = finding({
      tool: 'pmd',
      rule: 'CloseResource',
      file: 'src/main/java/demo/E.java',
      line: 9,
      message: 'Close it.',
    });
    const overflow = finding({
      tool: 'pmd',
      rule: 'MaxValueOverflow',
      file: 'src/main/java/demo/F.java',
      line: 7,
      message: 'This sum overflows.',
    });
    const typeError = finding({
      tool: 'typescript-typecheck',
      rule: 'TS2345',
      file: 'src/main/z.ts',
      line: 2,
      message: 'Wrong argument type.',
    });
    const ignored = finding({
      tool: 'errorprone',
      rule: 'CheckReturnValue',
      file: 'src/main/java/demo/B.java',
      line: 3,
      message: 'Use the result.',
    });
    const lines = summaryLines([mutant, ignored, unused, format, leak, overflow, typeError]);

    expect(lines.filter((line) => line.startsWith('  ') && !line.startsWith('    '))).toEqual([
      '  by area: format 1 · types 1 · lint 4 · mutation 1',
      '  src/main/z.ts',
      '  src/main/java/demo/F.java',
      '  src/main/java/demo/E.java',
      '  src/main/java/demo/C.java',
      '  src/main/java/demo/A.java',
      '  src/main/java/demo/B.java',
      '  src/main/java/demo/D.java',
    ]);
  });
});

describe('held findings in the console summary', () => {
  const held = (line: number): ReportEntry => ({
    ...finding({
      tool: 'eslint-lint',
      rule: 'no-console',
      file: 'src/a.ts',
      line,
      message: 'Use the logger.',
      entry: { rule: 'no-console', paths: ['src/a.ts'] },
    }),
    heldAtBase: 12,
    ratchet: { value: 12 },
  });
  const twelve = Array.from({ length: 12 }, (_, index) => held(index + 1));

  it('lists at most ten held findings, without their exception entries', () => {
    const lines = summaryLines([], { held: twelve });

    expect(lines.slice(3, -2)).toEqual([
      'Note: 12 existing lint findings in edited code (not failing, no more than before):',
      ...twelve
        .slice(0, 10)
        .map(
          (_, index) =>
            `  eslint-lint/no-console src/a.ts:${String(index + 1)} Use the logger. (12 at base and now; any increase fails)`,
        ),
      '  … 2 more; see reports/quality/diff/combined/report.txt',
    ]);
  });

  it('lists every held finding with its full message with --details', () => {
    const lines = summaryLines([], { held: twelve, details: true });

    expect(lines.filter((line) => line.startsWith('  eslint-lint/no-console'))).toHaveLength(12);
    expect(lines.filter((line) => line.includes('If this is intended'))).toHaveLength(12);
  });
});

describe('finding areas', () => {
  const PRESET_TOOLS = {
    typescript: [
      'eslint-lint',
      'eslint-errors',
      'eslint-logging',
      'eslint-module-effects',
      'entry-points',
      'prettier-format',
      'typescript-typecheck',
      'dependency-architecture',
      'coding-standards',
      'coupling',
      'test-runtime',
      'structure',
      'duplicates',
      'dead-code',
      'coverage',
      'test-console',
      'crap',
      'mutation',
      'repository-hygiene',
      'change-history',
    ],
    java: [
      'pmd',
      'spotbugs',
      'errorprone',
      'checkstyle',
      'archunit',
      'spring',
      'google-java-format',
      'palantir-java-format',
      'jacoco',
      'pit',
    ],
    kotlin: ['detekt', 'ktlint', 'ktfmt', 'kotlin-source', 'kotlinc'],
    python: [
      'ruff',
      'ruff-format',
      'black',
      'python-rules',
      'import-linter',
      'dependencies',
      'mypy',
      'pyright',
      'basedpyright',
      'coverage-py',
      'mutmut',
    ],
    go: ['gofmt', 'gofumpt', 'goimports', 'build', ...GO_LINTER_TOOLS, 'tests', 'race', 'facts'],
  };

  it.each(Object.entries(PRESET_TOOLS))(
    'places every %s tool in a fix-order area',
    (_preset, tools) => {
      expect(tools.filter((tool) => areaOf(tool) === 'other')).toEqual([]);
    },
  );
});
