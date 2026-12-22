import { appendFileSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { EDITED_LINE_SENTENCE } from '../../../../core/diff/comparison/positions/touched-lines.mts';
import { findingsSchemaErrors } from '../../../../core/diff/comparison/test-support/findings-schema-check.mts';
import { maskedDiagnostics } from '../../../../core/diff/reporting/test-support/output-expectations.mts';
import { fieldOf, listOf } from '../../../../shared/values/readers.mts';
import {
  createCleanProject,
  git,
  readReport,
  runNitpicker,
  runSnapshot,
  useCleanProjects,
  viewFindings,
} from './test-support/clean-project.mts';

const fixtureRoot = path.join(import.meta.dirname, '../fixtures/strict-clean');
const BANNED_FORM_OUTPUT = [
  '',
  'Quality snapshot summary',
  '✖ 1 enforceable finding',
  '  eslint-lint/no-restricted-syntax: Do not assert with `as`. Narrow the value (a discriminated union check or a zod parse) or give it the correct type at its source. `as const` is allowed.',
  '    src/main/features/greeting/domain/greet.ts:21:24',
  '    If this is intended, add {"rule":"no-restricted-syntax","paths":["src/main/features/greeting/domain/greet.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
  'By analyzer:',
  '  eslint-lint: 1 enforceable, 0 descriptive',
  'Ran only: eslint-lint. Run nitpicker without --analyzer before you finish.',
  'Full diagnostics: <path>',
  '',
].join('\n');
const FIXTURE_TIMEOUT_MS = 300_000;
const SCHEMA_ANALYZERS = ['eslint-lint', 'prettier-format', 'structure', 'dead-code', 'duplicates'];
const STATIC_ANALYZERS = [...SCHEMA_ANALYZERS, 'typescript-typecheck', 'entry-points'];
const STATEMENTS = Array.from({ length: 20 }, (_, index) => `  total += ${String(index + 3)};`);
const REFUSED_CODE = [
  '',
  'export function widen(value: unknown): string {',
  '      return value as string;',
  '}',
  '',
  'export function long(start: number): number {',
  '  let total = start;',
  ...STATEMENTS,
  '  return total;',
  '}',
  '',
].join('\n');

const lines = (...text: string[]) => `${text.join('\n')}\n`;
const WIDENED = "export const widened = ['a'] as readonly string[];";
const DOUBLED = 'const doubled = [1, 2].map((item) => item * 2);';
const TOTAL = 'export const total = doubled.reduce((sum, item) => sum + item, 0);';
const LOG = '  log([] as readonly string[]);';
const RUN = 'export function run(log: (value: readonly string[]) => void): void {';
const LOGGED = 'console.info([] as readonly string[]);';
const LEGACY = lines('export const first = 1;', WIDENED, 'export const last = 3;', '');
const LEGACY_FILES = {
  'src/main/legacy.ts': LEGACY,
  'src/main/moved.ts': lines(WIDENED, DOUBLED, TOTAL),
  'src/main/messy.ts': lines(
    'export const first = [ "a" ]   as readonly string[]',
    'export const second = [',
    '  "b",',
    '] as readonly string[]',
  ),
  'src/main/repeated.ts': lines(RUN, LOG, '  log([]);', LOG, '}'),
  'src/main/logged.ts': lines(LOGGED, 'console.info([]);', LOGGED),
};

describe('the strict-clean fixture project', () => {
  const { createProject: createFixtureProject, gitTemplate } = useCleanProjects(process.env);

  function createProject(): string {
    return createFixtureProject({ fixtureRoot, name: 'strict-clean' });
  }

  it(
    'passes `nitpicker --all` with no enforceable findings',
    async () => {
      const { exitCode, stderrText, summary, toolErrors, findings } =
        await runSnapshot(createProject());

      expect(stderrText).toBe('');
      expect(
        viewFindings(findings).filter(({ classification }) => classification === 'enforceable'),
      ).toEqual([]);
      expect(toolErrors).toEqual([]);
      expect(findingsSchemaErrors(findings)).toEqual([]);
      expect(fieldOf(summary, 'overallStatus')).toBe('clean');
      expect(fieldOf(summary, 'enforceableFindings')).toBe(0);
      expect(listOf(fieldOf(summary, 'tools')).length).toBeGreaterThan(10);
      expect(exitCode).toBe(0);
    },
    FIXTURE_TIMEOUT_MS,
  );

  it('accepts the config `nitpicker init` writes', async () => {
    const root = createProject();

    const init = await runNitpicker(root, ['init']);
    const { exitCode, stderrText, summary, toolErrors } = await runSnapshot(
      root,
      STATIC_ANALYZERS.flatMap((name) => ['--analyzer', name]),
    );

    expect(init.exitCode).toBe(0);
    expect(readFileSync(path.join(root, 'nitpicker.config.json'), 'utf8')).toBe(
      '{ "preset": "typescript" }\n',
    );
    expect(git(root, process.env, 'status', '--porcelain').toString()).toBe(
      '?? nitpicker.config.json\n',
    );
    expect(stderrText).toBe('');
    expect(toolErrors).toEqual([]);
    expect(fieldOf(summary, 'overallStatus')).toBe('clean');
    expect(exitCode).toBe(0);
  });

  it('fails when a banned form is added, so the run above is a real check', async () => {
    const root = createProject();
    const target = path.join(root, 'src/main/features/greeting/domain/greet.ts');
    writeFileSync(
      target,
      `${readFileSync(target, 'utf8')}\nexport const widened = ['a'] as readonly string[];\n`,
    );

    const { exitCode, stdoutText } = await runSnapshot(root, ['--analyzer', 'eslint-lint']);

    expect(exitCode).toBe(1);
    expect(maskedDiagnostics(stdoutText)).toBe(BANNED_FORM_OUTPUT);
  });

  it(
    'writes new findings that match spec/findings.schema.json, with every kind of field it fills in',
    async () => {
      const root = createProject();
      appendFileSync(path.join(root, 'src/main/features/greeting/domain/greet.ts'), REFUSED_CODE);
      git(root, process.env, 'add', '-A');
      git(root, process.env, 'commit', '-q', '-m', 'add code the gate refuses');
      await runNitpicker(root, [
        '--base',
        'HEAD~1',
        ...SCHEMA_ANALYZERS.flatMap((name) => ['--analyzer', name]),
        '--no-cache',
        '--output',
        path.join(root, 'reports/diff'),
      ]);
      const newFindings = readReport(root, 'reports/diff/new-findings.json');
      const views = viewFindings(newFindings);
      const fields = new Set(views.flatMap((finding) => finding.fields));
      const located = new Set(views.flatMap(({ location }) => Object.keys(location)));

      expect(findingsSchemaErrors(newFindings)).toEqual([]);
      expect(
        ['allowedForm', 'exception', 'exceptionList', 'ratchet'].filter(
          (field) => !fields.has(field),
        ),
      ).toEqual([]);
      expect(located.has('endLine')).toBe(true);
    },
    FIXTURE_TIMEOUT_MS,
  );

  describe('strict rules in touched code', () => {
    let sharedRoot: string;

    beforeAll(() => {
      sharedRoot = createCleanProject({
        fixtureRoot,
        gitTemplateRoot: gitTemplate(),
        name: 'strict-clean',
        environment: process.env,
        files: LEGACY_FILES,
      });
    });

    afterAll(() => {
      rmSync(sharedRoot, { recursive: true, force: true });
    });

    async function runBranch(branch: string, files: Record<string, string>) {
      git(sharedRoot, process.env, 'switch', '-q', '-f', '-c', branch, 'main');
      for (const [file, text] of Object.entries(files)) {
        writeFileSync(path.join(sharedRoot, file), text);
      }
      const result = await runNitpicker(sharedRoot, [
        '--base',
        'main',
        '--analyzer',
        'eslint-lint',
        '--output',
        'reports/diff',
      ]);
      return { ...result, summary: readReport(sharedRoot, 'reports/diff/summary.json') };
    }

    function runDifference(branch: string, edit: (text: string) => string) {
      return runBranch(branch, { 'src/main/legacy.ts': edit(LEGACY) });
    }

    async function newStrictLines(
      branch: string,
      files: Record<string, string>,
    ): Promise<string[]> {
      await runBranch(branch, files);
      return viewFindings(readReport(sharedRoot, 'reports/diff/new-findings.json'))
        .filter(({ rule }) => rule === 'no-restricted-syntax')
        .map(({ path: file, location }) => `${file}:${String(location['line'])}`);
    }

    it(
      'keeps a legacy violation baselined when the edit is elsewhere in the file',
      async () => {
        const { exitCode, summary } = await runDifference('elsewhere', (text) =>
          text.replace('first = 1', 'first = 2'),
        );

        expect(fieldOf(summary, 'newEnforceableFindings')).toBe(0);
        expect(exitCode).toBe(0);
      },
      FIXTURE_TIMEOUT_MS,
    );

    it('fails when the edit changes the line of a legacy violation, and says why', async () => {
      const { exitCode, stdoutText } = await runDifference('touched', (text) =>
        text.replace('string[];', 'string[], extra = 1;'),
      );

      expect(stdoutText).toBe(
        [
          'Base: main (argument)',
          '',
          'Quality gate summary',
          '✖ 1 new enforceable violation',
          `  eslint-lint/no-restricted-syntax: Do not assert with \`as\`. Narrow the value (a discriminated union check or a zod parse) or give it the correct type at its source. \`as const\` is allowed. ${EDITED_LINE_SENTENCE}`,
          '    src/main/legacy.ts:2:24',
          '    If this is intended, add {"rule":"no-restricted-syntax","paths":["src/main/legacy.ts"],"reason":"..."} to "exceptions" in nitpicker.config.json.',
          'Ran only: eslint-lint. Run nitpicker without --analyzer before you finish.',
          `Full diagnostics: ${sharedRoot}/reports/diff/report.txt`,
          '',
        ].join('\n'),
      );
      expect(exitCode).toBe(1);
    });

    it('holds a legacy line that the diff shows moved past unchanged code to the rule', async () => {
      const moved = await newStrictLines('moved', {
        'src/main/moved.ts': lines(DOUBLED, TOTAL, '', WIDENED, 'export { doubled };'),
      });

      expect(moved).toEqual(['src/main/moved.ts:4']);
    });

    it('keeps legacy findings baselined when the formatter rewrites the file', async () => {
      const formatted = await newStrictLines('formatted', {
        'src/main/messy.ts': lines(
          "export const first = ['a'] as readonly string[];",
          "export const second = ['b'] as readonly string[];",
        ),
      });

      expect(formatted).toEqual([]);
    });

    it('reports a repeated finding on the line the change added, not on a legacy one', async () => {
      const repeated = await newStrictLines('repeated', {
        'src/main/repeated.ts': lines(RUN, LOG, '  log([]);', LOG, LOG, '}'),
        'src/main/logged.ts': lines(LOGGED, LOGGED, 'console.info([]);', LOGGED),
      });

      expect(repeated.toSorted()).toEqual(['src/main/logged.ts:2', 'src/main/repeated.ts:5']);
    });
  });
});
