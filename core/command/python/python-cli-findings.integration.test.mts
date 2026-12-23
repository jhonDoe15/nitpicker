import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { runCli as nitpickerCli } from '../../cli.mts';
import { jscpdVersion as readJscpdVersion } from '../../tooling/jscpd/run-jscpd.mts';
import { commit } from '../../diff/git/test-support/git-repository.mts';
import { LEGACY_VIOLATION, usePythonFixtures } from './test-support/python-cli-harness.mts';
import { pickFields } from '../test-support/report-readers.mts';
import type { PresetRun } from '../test-support/fixture-types.mts';
import { fieldAt } from '../../../scripts/json/fields.mts';
import { fieldOf, listOf, parseJson } from '../../../shared/values/readers.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { RUFF_FORMAT_ADVICE } from '../../../languages/python/adapters/test-support/ruff-format-advice.mts';
import { loadLanguages } from '../../languages/language-table.mts';

await loadLanguages(['python']);

const jscpdVersion: () => string = readJscpdVersion;

const { callsLog, pythonRepository, run, temporaryRoot } = usePythonFixtures(nitpickerCli);

const FAILING_SUMMARY = [
  'Base: comparison-base (argument)',
  '',
  'Quality gate summary',
  '✖ 2 new enforceable violations',
  '  by area: format 1 · lint 1',
  '  by label: bug 1 · style 1 (focus with --label <label>)',
  '  ruff/B006: Do not use mutable data structures for argument defaults. Default to `None` and create the value inside the function, or use an immutable default such as a tuple.',
  '    src/demo/a.py:2:1',
  '    If this is intended, add {"rule":"B006","paths":["src/demo/a.py"],"reason":"..."} to "python.exceptions" in nitpicker.config.json.',
  `  ruff-format/format: File is not formatted with ruff (detected; set "python.formatter" if wrong). ${RUFF_FORMAT_ADVICE}`,
  '    src/demo/a.py',
  'Full diagnostics: <path>',
  '',
].join('\n');

const FORMAT_LINE =
  "Format with ruff: ruff format --isolated --target-version py38 --line-length 88 --config 'format.quote-style = \"double\"' --config 'indent-width = 4' .";

function summaryOf({ output }: Pick<PresetRun, 'output'>): string {
  expect(output.out.split('\n')[0]).toBe(FORMAT_LINE);
  return output.out
    .replace(/^Format with ruff: .*\n/, '')
    .replace(/Full diagnostics: .*/, 'Full diagnostics: <path>');
}

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('nitpicker with "preset": "python"', () => {
  it('passes when the change adds no finding and keeps the legacy one baselined', async () => {
    const root = pythonRepository();
    writeFiles(root, { 'src/demo/a.py': 'import os\n\n\n\ndef value():\n    return 1\n' });
    commit(root, 'move only');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(0);
    expect(pickFields(fieldOf(result.json('summary.json'), 'tools'), 'name', 'version')).toEqual([
      ['python', `ruff@0.9.9;mypy@1.13.0;coverage@7.6.1;unittest;jscpd@${jscpdVersion()}`],
      ['mutation', 'mutmut@3.8.0;pytest@8.3.1;pytest-django@missing'],
      ['repository-hygiene', '1'],
    ]);
  });
  it('fails on a new lint finding and a new unformatted file in every report format', async () => {
    const root = pythonRepository();
    writeFiles(root, {
      'violations.txt': `${LEGACY_VIOLATION}B006|src/demo/a.py|Do not use mutable data structures for argument defaults\n`,
      'unformatted.txt': 'src/demo/a.py\n',
    });
    commit(root, 'add violations');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(summaryOf(result)).toBe(FAILING_SUMMARY);
    expect(result.json('new-findings.json')).toEqual([
      {
        tool: 'ruff',
        rule: 'B006',
        path: 'src/demo/a.py',
        identity: 'fp:nitpicker/subject=Do not use mutable data structures for argument defaults',
        message:
          'Do not use mutable data structures for argument defaults. Default to `None` and create the value inside the function, or use an immutable default such as a tuple. If this is intended, add {"rule":"B006","paths":["src/demo/a.py"],"reason":"..."} to "python.exceptions" in nitpicker.config.json.',
        allowedForm:
          'Default to `None` and create the value inside the function, or use an immutable default such as a tuple.',
        exception: { rule: 'B006', paths: ['src/demo/a.py'], reason: '...' },
        exceptionList: 'python.exceptions',
        classification: 'enforceable',
        location: { line: 2, column: 1 },
      },
      {
        tool: 'ruff-format',
        rule: 'format',
        path: 'src/demo/a.py',
        identity: 'format',
        message: `File is not formatted with ruff (detected; set "python.formatter" if wrong). ${RUFF_FORMAT_ADVICE}`,
        classification: 'enforceable',
      },
    ]);
    const sarif = parseJson(readFileSync(path.join(result.reports, 'report.sarif'), 'utf8'));
    expect(
      listOf(fieldAt(sarif, 'runs', 0, 'results')).map((entry) => fieldOf(entry, 'ruleId')),
    ).toEqual(['ruff/B006', 'ruff-format/format']);
    const junit = readFileSync(path.join(result.reports, 'report.junit.xml'), 'utf8');
    expect([...junit.matchAll(/<testcase [^>]*name="([^"]*)"/gu)].map(([, name]) => name)).toEqual([
      'python',
      'mutation',
      'repository-hygiene',
      'ruff/B006 src/demo/a.py:2',
      'ruff-format/format src/demo/a.py',
    ]);
  });
  it('fails on a type error, a one-way rule and an inline ignore, each naming the allowed form', async () => {
    const root = pythonRepository();
    writeFiles(root, {
      'type-errors.txt':
        'src/demo/a.py:4: error: Incompatible return value type (got "int", expected "str")  [return-value]\n',
      'rules.json': JSON.stringify([
        { rule: 'frozen-dataclass', path: 'src/demo/a.py', subject: 'Order', line: 6 },
        { rule: 'no-inline-suppression', path: 'src/demo/a.py', subject: 'noqa', line: 7 },
      ]),
    });
    commit(root, 'add findings');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(
      listOf(result.json('new-findings.json')).map((entry) => [
        `${String(fieldOf(entry, 'tool'))}/${String(fieldOf(entry, 'rule'))}`,
        fieldOf(entry, 'identity'),
        fieldOf(entry, 'message'),
      ]),
    ).toEqual([
      [
        'mypy/return-value',
        'Incompatible return value type (got "int", expected "str")',
        'Incompatible return value type (got "int", expected "str"). Fix the type; inline ignores are banned. If this is intended, add {"rule":"return-value","paths":["src/demo/a.py"],"reason":"..."} to "python.exceptions" in nitpicker.config.json.',
      ],
      [
        'python-rules/frozen-dataclass',
        'Order',
        'Dataclass Order is not frozen. Declare records as `@dataclass(frozen=True)` and build a changed copy with `dataclasses.replace`. If this is intended, add {"rule":"frozen-dataclass","paths":["src/demo/a.py"],"reason":"..."} to "python.exceptions" in nitpicker.config.json.',
      ],
      [
        'python-rules/no-inline-suppression',
        'noqa',
        'Inline suppression `# noqa`. Remove the comment and fix the code. If this is intended, add {"rule":"no-inline-suppression","paths":["src/demo/a.py"],"reason":"..."} to "python.exceptions" in nitpicker.config.json.',
      ],
    ]);
  });
  it('lifts a rule for some paths with python.exceptions and lists the exception', async () => {
    const root = pythonRepository();
    writeFiles(root, {
      'nitpicker.config.json': JSON.stringify({
        preset: 'python',
        python: {
          exceptions: [{ rule: 'T201', paths: ['scripts/**'], reason: 'command line scripts' }],
        },
      }),
      'violations.txt': `${LEGACY_VIOLATION}T201|scripts/run.py|\`print\` found\n`,
    });
    commit(root, 'print in a script');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(0);
    expect(result.json('new-findings.json')).toEqual([]);
    expect(fieldOf(result.json('summary.json'), 'configOverrides')).toEqual([
      'preset: "python"',
      'exception: {"rule":"T201","paths":["scripts/**"],"reason":"command line scripts"}',
    ]);
  });
  it('keeps a rule that an exception for other paths does not lift', async () => {
    const root = pythonRepository();
    writeFiles(root, {
      'nitpicker.config.json': JSON.stringify({
        preset: 'python',
        python: { exceptions: [{ rule: 'T201', paths: ['scripts/**'], reason: 'scripts' }] },
      }),
      'violations.txt': `${LEGACY_VIOLATION}T201|src/demo/a.py|\`print\` found\n`,
    });
    commit(root, 'print in the library');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(pickFields(result.json('new-findings.json'), 'rule', 'message')).toEqual([
      [
        'T201',
        '`print` found. Use `logging`: `logger = logging.getLogger(__name__)`, then `logger.info(...)`. For program output, take a `TextIO` parameter and write with `out.write(...)` or `print(..., file=out)`; the entry point passes `sys.stdout`. If this is intended, add {"rule":"T201","paths":["src/demo/a.py"],"reason":"..."} to "python.exceptions" in nitpicker.config.json.',
      ],
    ]);
  });
  it('uses the type checker the project configures, pyright here', async () => {
    const calls = callsLog();
    const root = pythonRepository({ 'pyrightconfig.json': '{}\n' });
    writeFiles(root, {
      'pyright.json': JSON.stringify({
        generalDiagnostics: [
          {
            file: 'src/demo/a.py',
            severity: 'error',
            message: 'Bad\n  detail',
            range: { start: { line: 3, character: 4 } },
            rule: 'reportReturnType',
          },
        ],
      }),
    });
    commit(root, 'a type error');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(result.json('new-findings.json')).toEqual([
      {
        tool: 'pyright',
        rule: 'reportReturnType',
        path: 'src/demo/a.py',
        identity: 'Bad',
        message:
          'Bad. Fix the type; inline ignores are banned. If this is intended, add {"rule":"reportReturnType","paths":["src/demo/a.py"],"reason":"..."} to "python.exceptions" in nitpicker.config.json.',
        allowedForm: 'Fix the type; inline ignores are banned.',
        exception: { rule: 'reportReturnType', paths: ['src/demo/a.py'], reason: '...' },
        exceptionList: 'python.exceptions',
        classification: 'enforceable',
        location: { line: 4, column: 5 },
      },
    ]);
    const typeCheckerRuns = calls().filter(({ args }) => !args.includes('--version'));
    expect(typeCheckerRuns.some(({ tool }) => tool === 'pyright')).toBe(true);
    expect(typeCheckerRuns.some(({ tool }) => tool === 'mypy')).toBe(false);
  });
  it('reports a project without a type checker as a tool error', async () => {
    const root = pythonRepository();
    const broken = temporaryRoot('nitpicker-python-broken-checkers-');
    for (const name of ['mypy', 'pyright', 'basedpyright']) {
      rmSync(path.join(root, '.venv/bin', name));
      writeFileSync(path.join(broken, name), '#!/bin/sh\nexit 1\n', { mode: 0o755 });
    }
    vi.stubEnv('PATH', `${broken}${path.delimiter}${process.env['PATH'] ?? ''}`);
    writeFiles(root, { 'src/demo/b.py': 'x = 1\n' });
    commit(root, 'change');

    const result = await run(root);

    expect(result.exitCode).toBe(2);
    expect(pickFields(result.json('tool-errors.json'), 'tool', 'rule', 'snapshot')).toEqual([
      ['python', 'types-failed', 'base'],
      ['python', 'types-failed', 'head'],
    ]);
  });
  it('reports an error of the design facts producer as one tool error instead of passing', async () => {
    const root = pythonRepository();
    writeFiles(root, {
      'design-facts.json': JSON.stringify({ error: 'RecursionError (calls.py:12)' }),
    });
    commit(root, 'add a file the producer cannot read');

    const result = await run(root);

    expect(result.exitCode).toBe(2);
    expect(pickFields(result.json('tool-errors.json'), 'tool', 'rule', 'snapshot')).toEqual([
      ['python', 'design-failed', 'head'],
    ]);
  });
});
