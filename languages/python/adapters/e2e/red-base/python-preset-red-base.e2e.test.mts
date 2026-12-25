import { cpSync, mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import {
  commitBranch,
  commitBranchFrom,
  fixture,
  gate,
  git,
  installPackages,
} from '../test-support/python-e2e-support.mts';
import type { GateResult, Files } from '../test-support/python-e2e-types.mts';
import { linkSentence } from '../../../../../shared/messages/test-support/link-sentence.mts';
import {} from '../test-support/python-gate-support.mts';
import { loadLanguages } from '../../../../../core/languages/language-table.mts';

await loadLanguages(['python']);

const pythonE2eEnabled = process.env['NITPICKER_PYTHON_E2E'] === '1';

const TEST_PATH = 'tests/test_greeter.py';
const FAILING_TEST =
  'from demo.greeter import greet\n\n\ndef test_greet():\n    assert greet("Ada") == "Hi, Ada!"\n';
const PASSING_TEST = FAILING_TEST.replace('Hi, Ada!', 'Hello, Ada!');
const VIOLATION = 'import sys\n\n\ndef f( a,b ):\n    return a+b\n';
const LEGACY_EDIT = 'import os\n\n\ndef value():\n    return 1 + 0\n';

const enforceable = (result: GateResult) =>
  result
    .json('new-findings.json')
    .filter(({ classification }) => classification === 'enforceable')
    .map(({ tool, rule }) => `${tool} ${rule}`)
    .sort();

describe.skipIf(!pythonE2eEnabled)('Python preset on a base whose tests fail', () => {
  let project: string;

  beforeAll(() => {
    project = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-python-red-base-')));
    cpSync(fixture, project, { recursive: true });
    git(project, 'init', '-q', '-b', 'main');
    git(project, 'add', '-A');
    git(project, 'commit', '-q', '-m', 'main');
    installPackages(project, ['-e', '.', 'coverage', 'mutmut', 'pytest', 'mypy']);
    commitBranch(project, 'red-base', { [TEST_PATH]: FAILING_TEST });
    const root = project;
    function from(name: string, files: Files, parent: string) {
      commitBranchFrom({ root, name, files, from: parent });
    }
    from('repaired', { [TEST_PATH]: PASSING_TEST }, 'red-base');
    from('repaired-with-violation', { 'src/demo/bad.py': VIOLATION }, 'repaired');
    from('still-red', { 'src/demo/extra.py': 'EXTRA = 1\n' }, 'red-base');
    from('repaired-legacy-edit', { 'src/demo/legacy.py': LEGACY_EDIT }, 'repaired');
  });

  afterAll(() => {
    rmSync(project, { recursive: true, force: true });
  });

  it('passes a change that repairs the tests, with the failing base as a note and the untested legacy code unchanged', async () => {
    const result = await gate(project, 'repaired', { base: 'red-base' });

    expect(result.exitCode, result.text).toBe(0);
    expect(result.json('tool-errors.json')).toEqual([]);
    expect(enforceable(result)).toEqual([]);
    expect(result.json('notes.json')).toEqual([
      {
        tool: 'python',
        snapshot: 'base',
        rule: 'tests-failed',
        path: '.',
        message: `Tests fail on the base:\n  tests/test_greeter.py::test_greet\n${linkSentence('baseTestsFail')}`,
      },
    ]);
  });

  it('still fails a new violation next to a failing base', async () => {
    const result = await gate(project, 'repaired-with-violation', { base: 'red-base' });

    expect(result.exitCode, result.text).toBe(1);
    expect(enforceable(result)).toEqual([
      'mutmut mutant-nocoverage',
      'mypy no-untyped-def',
      'ruff F401',
      'ruff-format format',
    ]);
  });

  it('fails the untested lines of an edited legacy async function', async () => {
    const result = await gate(project, 'repaired-legacy-edit', { base: 'red-base' });

    expect(result.exitCode, result.text).toBe(1);
    expect(enforceable(result)).toEqual(Array(3).fill('mutmut mutant-nocoverage'));
  });

  it('still fails when the head fails its tests too', async () => {
    const result = await gate(project, 'still-red', { base: 'red-base' });

    expect(result.exitCode, result.text).toBe(1);
    expect(result.json('notes.json')).toEqual([]);
    expect(
      result.json('tool-errors.json').map(({ snapshot, rule }) => `${snapshot} ${rule}`),
    ).toEqual([
      'base tests-failed-skipped',
      'head tests-failed-skipped',
      'base tests-failed',
      'head tests-failed',
    ]);
  });
});
