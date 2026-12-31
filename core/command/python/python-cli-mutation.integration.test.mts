import { describe, expect, it } from 'vitest';
import { runCli as nitpickerCli } from '../../cli.mts';
import { commit } from '../../diff/git/test-support/git-repository.mts';
import { LEGACY_VIOLATION, usePythonFixtures } from './test-support/python-cli-harness.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { pickFields, stringMatching, toolNames } from '../test-support/report-readers.mts';
import { linkSentence } from '../../../shared/messages/test-support/link-sentence.mts';
import type { PresetRun } from '../test-support/fixture-types.mts';
import { fieldOf, listOf } from '../../../shared/values/readers.mts';
import { loadLanguages } from '../../languages/language-table.mts';

await loadLanguages(['python']);

const { callsLog, pythonRepository, run } = usePythonFixtures(nitpickerCli);

const mutantFindings = (result: Pick<PresetRun, 'json'>) =>
  listOf(result.json('new-findings.json')).filter(
    (entry) => fieldOf(entry, 'rule') !== 'mutation-summary',
  );

describe('nitpicker with "preset": "python" and mutation testing', () => {
  const MUTATED_VALUE =
    'def x_value__mutmut_orig():\n    return 1\n\n\ndef x_value__mutmut_1():\n    return 2\n\n\ndef x_value__mutmut_2():\n    return 3\n';
  const mutants = (exitCodes: readonly number[]) =>
    JSON.stringify({
      'src/demo/a.py': {
        exitCodes: Object.fromEntries(
          exitCodes.map((code, index) => [`demo.a.x_value__mutmut_${String(index + 1)}`, code]),
        ),
        mutated: MUTATED_VALUE,
      },
    });
  it('fails a new surviving mutant and reports it with the function and the change', async () => {
    const root = pythonRepository({ 'mutants-data.json': mutants([1]) });
    writeFiles(root, { 'mutants-data.json': mutants([1, 0]) });
    commit(root, 'a mutant survives');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(mutantFindings(result)).toEqual([
      {
        tool: 'mutmut',
        rule: 'mutant-survived',
        path: 'src/demo/a.py',
        identity: 'value|1→3#1',
        message:
          'Survived number: replacing `1` with `3` fails no test. Add an assertion that would. If no input can tell the two apart, simplify the code so this mutant disappears. If this is intended, add {"rule":"mutant-survived","paths":["src/demo/a.py"],"function":"value","reason":"..."} to "exceptions" in nitpicker.config.json.',
        allowedForm:
          'Add an assertion that would. If no input can tell the two apart, simplify the code so this mutant disappears.',
        exception: {
          rule: 'mutant-survived',
          paths: ['src/demo/a.py'],
          function: 'value',
          reason: '...',
        },
        exceptionList: 'exceptions',
        classification: 'enforceable',
        symbol: 'value',
        anchor: { key: stringMatching(/^mutant:/u), requireUnchangedLine: true },
        location: { line: 5 },
        enclosingFunction: { name: 'value', startLine: 4, endLine: 5 },
      },
    ]);
  });
  it('fails a new mutant that no test reaches', async () => {
    const root = pythonRepository({ 'mutants-data.json': mutants([1]) });
    writeFiles(root, { 'mutants-data.json': mutants([1, 33]) });
    commit(root, 'a mutant is not covered');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(mutantFindings(result)).toEqual([
      {
        tool: 'mutmut',
        rule: 'mutant-nocoverage',
        path: 'src/demo/a.py',
        identity: 'value|1→3#1',
        message:
          'NoCoverage number: no test runs this code. Add a test that reaches it. If this is intended, add {"rule":"mutant-nocoverage","paths":["src/demo/a.py"],"function":"value","reason":"..."} to "exceptions" in nitpicker.config.json.',
        allowedForm: 'Add a test that reaches it.',
        exception: {
          rule: 'mutant-nocoverage',
          paths: ['src/demo/a.py'],
          function: 'value',
          reason: '...',
        },
        exceptionList: 'exceptions',
        classification: 'enforceable',
        symbol: 'value',
        anchor: { key: stringMatching(/^mutant:/u), requireUnchangedLine: true },
        location: { line: 5 },
        enclosingFunction: { name: 'value', startLine: 4, endLine: 5 },
      },
    ]);
  });
  it('does not fail the survivor the base already had, even when its line moves', async () => {
    const root = pythonRepository({ 'mutants-data.json': mutants([0]) });
    writeFiles(root, { 'src/demo/a.py': 'import os\n\n\n\ndef value():\n    return 1\n' });
    commit(root, 'move the function');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(0);
    expect(mutantFindings(result)).toEqual([]);
  });
  it('lists the mutants that are neither killed, survived nor uncovered without failing', async () => {
    const root = pythonRepository({ 'mutants-data.json': mutants([1]) });
    writeFiles(root, { 'mutants-data.json': mutants([36]) });
    commit(root, 'a mutant times out');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(0);
    expect(mutantFindings(result)).toEqual([
      {
        tool: 'mutmut',
        rule: 'mutant-timeout',
        path: 'src/demo/a.py',
        identity: 'value|1→2#1',
        message: 'Timeout number',
        classification: 'descriptive',
        symbol: 'value',
        anchor: { key: stringMatching(/^mutant:/u), requireUnchangedLine: true },
        location: { line: 5 },
      },
    ]);
  });
  const IMPORTING = {
    'src/demo/a.py': 'from demo import b\n\n\ndef value():\n    return 1\n',
    'src/demo/b.py': 'y = 0\n',
  };
  it.each([
    ['an unrelated source was added', {}, { 'src/demo/b.py': 'x = 1\n' }, ['src/demo/a.py.meta']],
    ['the source itself changed', {}, { 'src/demo/a.py': 'def value():\n    return 3\n' }, []],
    ['a module it imports changed', IMPORTING, { 'src/demo/b.py': 'y = 1\n' }, []],
    [
      'a test changed too',
      {},
      { 'tests/test_a.py': 'from demo import a\n\nx = 2\n', 'src/demo/b.py': 'x = 1\n' },
      [],
    ],
  ])(
    'reuses the base results of the untouched modules on head when %s',
    async (_, before, changes, reused) => {
      const calls = callsLog();
      const root = pythonRepository({
        'mutants-data.json': mutants([0]),
        'tests/test_a.py': 'x = 1\n',
        ...before,
      });
      writeFiles(root, changes);
      commit(root, 'change');

      const result = await run(root);

      expect(result.exitCode, result.text).toBe(0);
      const seeded = calls()
        .filter(({ tool }) => tool === 'mutmut-seeded')
        .map(({ seeded: files }) => files);
      expect(seeded).toEqual([[], reused]);
    },
  );
  it('keeps the lint and format findings when mutmut is missing, and says how to disable mutation', async () => {
    const root = pythonRepository({ 'no-mutmut.txt': '' });
    writeFiles(root, {
      'violations.txt': `${LEGACY_VIOLATION}B006|src/demo/a.py|Mutable default\n`,
    });
    commit(root, 'a new violation');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(pickFields(result.json('new-findings.json'), 'rule')).toEqual([['B006']]);
    const missing = (snapshot: string) => ({
      tool: 'mutation',
      snapshot,
      rule: 'mutation-failed',
      path: '.',
      message: `mutmut was not found in the virtualenv environment: install it there (for example as a dev dependency), or set "python.environment" to the environment that has it. To run without mutation testing, add "mutation" to "disable" in nitpicker.config.json. ${linkSentence('mutmutFails')}`,
    });
    expect(result.json('tool-errors.json')).toEqual([missing('base'), missing('head')]);
  });
  it('does not run mutmut when mutation is disabled', async () => {
    const calls = callsLog();
    const root = pythonRepository({
      'nitpicker.config.json': '{ "preset": "python", "disable": ["mutation"] }\n',
      'no-mutmut.txt': '',
    });
    writeFiles(root, { 'src/demo/b.py': 'x = 1\n' });
    commit(root, 'change');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(0);
    expect(toolNames(result.json('summary.json'))).toEqual(['python', 'repository-hygiene']);
    expect(calls().filter(({ tool }) => tool === 'mutmut')).toEqual([]);
  });
  it('does not run mutmut when the tests fail, and the tests-not-run error is the only one', async () => {
    const calls = callsLog();
    const root = pythonRepository();
    writeFiles(root, { 'test-exit.txt': '1\n' });
    commit(root, 'break the tests');

    const result = await run(root);

    expect(result.exitCode).toBe(2);
    expect(pickFields(result.json('tool-errors.json'), 'rule')).toEqual([['tests-not-run']]);
    expect(calls().filter(({ tool }) => tool === 'mutmut')).toHaveLength(1);
  });
  it('reports a failing mutmut run as a tool error on head', async () => {
    const root = pythonRepository();
    writeFiles(root, { 'mutmut-exit.txt': '2\n' });
    commit(root, 'break mutmut');

    const result = await run(root);

    expect(result.exitCode).toBe(2);
    expect(result.json('tool-errors.json')).toEqual([
      {
        tool: 'mutation',
        snapshot: 'head',
        rule: 'mutation-failed',
        path: '.',
        message: `mutmut run exited 2 in the virtualenv environment:\nFailed to run clean test\n${linkSentence('mutmutFails')}`,
      },
    ]);
  });
});
