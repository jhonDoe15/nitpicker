import path from 'node:path';
import { readFileSync } from 'node:fs';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { RUFF_FORMAT_ADVICE } from '../../test-support/ruff-format-advice.mts';
import {
  GREETER_HI,
  GREETER_HI_TEST,
  LEGACY_MOVED,
  TYPE_ERROR,
  VIOLATION,
} from '../test-support/python-preset-data.mts';
import {
  commitBranch,
  gate,
  summarize,
  useRepositories,
} from '../test-support/python-e2e-support.mts';
import type { GateResult } from '../test-support/python-e2e-types.mts';
import {
  GATE_PACKAGES,
  parseSarif,
  anyString,
  enforceable,
  EXCEPTION_HINT,
  exceptionRoutes,
  pythonExceptionRoute,
  reportedLines,
  withoutMutants,
} from '../test-support/python-gate-support.mts';
import { helpUriProblems } from '../../../../../shared/reference/test-support/help-uris.mts';
import { loadLanguages } from '../../../../../core/languages/language-table.mts';

await loadLanguages(['python']);

const { fixtureRepository, removeRepositories } = useRepositories();

const pythonE2eEnabled = process.env['NITPICKER_PYTHON_E2E'] === '1';

describe.skipIf(!pythonE2eEnabled)('Python preset lint and type gates end to end', () => {
  let project: string;
  let violation: GateResult;
  beforeAll(async () => {
    project = fixtureRepository(GATE_PACKAGES);
    commitBranch(project, 'clean', {
      'src/demo/greeter.py': GREETER_HI,
      'tests/test_greeter.py': GREETER_HI_TEST,
    });
    commitBranch(project, 'moved', { 'src/demo/legacy.py': LEGACY_MOVED });
    commitBranch(project, 'violation', { 'src/demo/bad.py': VIOLATION });
    commitBranch(project, 'type-error', { 'src/demo/typed.py': TYPE_ERROR });
    violation = await gate(project, 'violation');
  });
  afterAll(removeRepositories);
  it('passes a change that alters behaviour: base tests run against base code, not the editable head install', async () => {
    const result = await gate(project, 'clean');

    expect(result.exitCode, result.text).toBe(0);
    expect(result.json('summary.json').overallStatus).toBe('completed');
    const [python, mutation] = result.json('summary.json').tools;
    expect(python.version).toMatch(
      /^ruff@[\d.]+;mypy@[\d.]+;coverage@[\d.]+;pytest@[\d.]+;jscpd@[\d.]+$/,
    );
    expect(mutation.version).toMatch(/^mutmut@3\.[\d.]+;pytest@[\d.]+;pytest-django@missing$/);
    expect(python.unchanged).toBeGreaterThan(0);
  });
  it('keeps the legacy violation baselined when its line moves', async () => {
    const result = await gate(project, 'moved');

    expect(result.exitCode, result.text).toBe(0);
    expect(
      summarize(result.json('new-findings.json').filter(({ tool }) => tool !== 'coverage')),
    ).toEqual([]);
  });
  it('fails a new lint violation and a new unformatted file in every report format', () => {
    expect(violation.exitCode, violation.text).toBe(1);
    expect(
      summarize(
        violation
          .json('new-findings.json')
          .filter(({ classification }) => classification === 'enforceable'),
      ),
    ).toEqual([
      'mutmut mutant-nocoverage bad.py',
      'mypy no-untyped-def bad.py',
      'ruff F401 bad.py',
      'ruff-format format bad.py',
    ]);
    expect(helpUriProblems(violation.json('new-findings.json'))).toEqual([]);
    const sarif = parseSarif(readFileSync(path.join(violation.reports, 'report.sarif'), 'utf8'));
    expect(sarif.runs[0].results.map(({ ruleId }) => ruleId)).toEqual([
      'coupling/module-coupling',
      'coupling/module-coupling',
      'coupling/module-coupling',
      'coverage/line-coverage',
      'coverage/uncovered-function',
      'mutmut/mutant-nocoverage',
      'mypy/no-untyped-def',
      'ruff/F401',
      'ruff-format/format',
    ]);
    const junit = readFileSync(path.join(violation.reports, 'report.junit.xml'), 'utf8');
    expect(
      [...junit.matchAll(/<testcase classname="quality\.diff\.new-findings" name="([^"]+)"/g)].map(
        ([, name]) => name,
      ),
    ).toEqual([
      'mutmut/mutant-nocoverage src/demo/bad.py:5',
      'mypy/no-untyped-def src/demo/bad.py:4',
      'ruff/F401 src/demo/bad.py:1',
      'ruff-format/format src/demo/bad.py',
    ]);
    expect(reportedLines(violation.text)).toEqual([
      'src/demo/bad.py',
      'line 1: `sys` imported but unused. [ruff/F401]',
      'Style:',
      'File is not formatted with ruff (detected; set "python.formatter" if wrong). ' +
        `${RUFF_FORMAT_ADVICE} [ruff-format/format]`,
      'f (lines 4-5)',
      'line 4: Function is missing a type annotation. Fix the type; inline ignores are banned. ' +
        '[mypy/no-untyped-def]',
      EXCEPTION_HINT,
    ]);
    expect(exceptionRoutes(violation)).toEqual([
      pythonExceptionRoute('F401', 'src/demo/bad.py:1:8'),
      pythonExceptionRoute('no-untyped-def', 'src/demo/bad.py:4:1'),
    ]);
  });
  it('fails a new type error found by mypy, strict by default, and keeps the legacy ones baselined', async () => {
    const result = await gate(project, 'type-error');

    expect(result.exitCode, result.text).toBe(1);
    expect(withoutMutants(enforceable(result))).toEqual(['mypy return-value typed.py']);
    expect(reportedLines(result.text)).toEqual([
      'src/demo/typed.py',
      'double (lines 1-2)',
      'line 2: Incompatible return value type (got "int", expected "str"). ' +
        'Fix the type; inline ignores are banned. [mypy/return-value]',
      EXCEPTION_HINT,
    ]);
    expect(exceptionRoutes(result)).toEqual([
      pythonExceptionRoute('return-value', 'src/demo/typed.py:2:12'),
    ]);
  });
  it('reports line coverage as a descriptive finding', () => {
    expect(violation.json('new-findings.json').filter(({ tool }) => tool === 'coverage')).toEqual([
      {
        tool: 'coverage',
        rule: 'line-coverage',
        path: 'src/demo/bad.py',
        identity: 'line-coverage',
        message: 'line-coverage 0% (0/3)',
        classification: 'descriptive',
        metric: { name: 'line-coverage', value: 0 },
      },
      {
        tool: 'coverage',
        rule: 'uncovered-function',
        path: 'src/demo/bad.py',
        identity: anyString(),
        message: 'Function f is not covered',
        classification: 'descriptive',
        symbol: 'f',
      },
    ]);
  });
});
