import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { runCli } from '../../cli.mts';
import { maskedDiagnostics } from '../../diff/reporting/test-support/output-expectations.mts';
import { commit } from '../../diff/git/test-support/git-repository.mts';
import { LEGACY_VIOLATION, usePythonFixtures } from './test-support/python-cli-harness.mts';
import {
  FOLLOWED_CHECKS,
  conventionsChange,
  formatterChecks,
} from './test-support/formatter-conventions.mts';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { enforceableFindings, pickFields } from '../test-support/report-readers.mts';
import { linkSentence } from '../../../shared/messages/test-support/link-sentence.mts';
import { fieldOf, listOf, textOf } from '../../../shared/values/readers.mts';
import { loadLanguages } from '../../languages/language-table.mts';

await loadLanguages(['java', 'python', 'go']);

const { callsLog, pythonRepository, run, temporaryRoot } = usePythonFixtures(runCli);

describe('nitpicker with "preset": "python" running the project', () => {
  it('fails a change that leaves the project without any test', async () => {
    const root = pythonRepository();
    writeFiles(root, { 'test-exit.txt': '5\n' });
    commit(root, 'delete the tests');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(result.json('new-findings.json')).toEqual([
      {
        tool: 'python',
        rule: 'no-tests-ran',
        path: '.',
        identity: 'no-tests-ran',
        message: 'No tests ran. Keep the project tests, or restore the ones this change removed.',
        classification: 'enforceable',
      },
    ]);
  });
  it('reports a failing test run on head as a tool error with exit 2 instead of throwing', async () => {
    const root = pythonRepository();
    writeFiles(root, { 'test-exit.txt': '1\n' });
    commit(root, 'break the tests');

    const result = await run(root);

    expect(result.exitCode).toBe(2);
    expect(result.output.err).toBe('');
    expect(fieldOf(result.json('summary.json'), 'overallStatus')).toBe('tool-error');
    expect(result.json('tool-errors.json')).toEqual([
      {
        tool: 'python',
        snapshot: 'head',
        rule: 'tests-not-run',
        path: '.',
        message: `coverage run exited 1 in the virtualenv environment:\n1 failed: test_greet`,
      },
    ]);
  });
  it('reports a missing environment as a tool error', async () => {
    const root = pythonRepository({
      'nitpicker.config.json':
        '{ "preset": "python", "python": { "environment": "no-such-venv" } }\n',
    });
    writeFiles(root, { 'src/demo/b.py': 'x = 1\n' });
    commit(root, 'change');

    const result = await run(root);

    expect(result.exitCode).toBe(2);
    const message = `No Python environment at ${path.join(root, 'no-such-venv')} (${path.join(root, 'no-such-venv/bin')} does not exist): create it, or set "python.environment". ${linkSentence('pythonEnvironment')}`;
    expect(
      listOf(result.json('tool-errors.json')).toSorted((a, b) =>
        `${textOf(fieldOf(a, 'tool'))} ${textOf(fieldOf(a, 'snapshot'))}`.localeCompare(
          `${textOf(fieldOf(b, 'tool'))} ${textOf(fieldOf(b, 'snapshot'))}`,
        ),
      ),
    ).toEqual(
      ['mutation', 'python'].flatMap((tool) =>
        ['base', 'head'].map((snapshot) => ({ tool, snapshot, message })),
      ),
    );
  });
  it('runs base sources, not the head ones, against the environment of the checkout', async () => {
    const calls = callsLog();
    const root = pythonRepository();
    writeFiles(root, { 'src/demo/a.py': 'def value():\n    return 2\n' });
    commit(root, 'change behaviour');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(0);
    const testRuns = calls().filter(({ tool, args }) => tool === 'coverage' && args[0] === 'run');
    expect(testRuns).toHaveLength(2);
    expect(testRuns[0]?.cwd).not.toBe(testRuns[1]?.cwd);
    expect(testRuns.map(({ pythonPath }) => pythonPath.split(path.delimiter)[0])).toEqual(
      testRuns.map(({ cwd }) => path.join(cwd, 'src')),
    );
    expect(testRuns.map(({ cwd }) => cwd)).not.toContain(root);
  });
  it('passes the followed conventions to the formatter when the runner runs in the test process', async () => {
    const calls = callsLog();
    const root = conventionsChange(pythonRepository);

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(0);
    expect(formatterChecks(calls())).toEqual(FOLLOWED_CHECKS);
  });
  it('rejects the TypeScript-only config keys', async () => {
    const root = pythonRepository({
      'nitpicker.config.json': '{ "preset": "python", "layout": { "sourceRoots": ["src"] } }\n',
    });

    const result = await run(root);

    expect(result.exitCode).toBe(2);
    expect(result.output.err).toBe(
      'nitpicker failed: nitpicker.config.json: "layout.sourceRoots" is not supported with "preset": "python": ' +
        'it describes TypeScript source folders. Layout keys with python: sharedRoots, featureRoots\n',
    );
  });
  it('gates a snapshot with --all', async () => {
    const root = pythonRepository();
    const reports = path.join(temporaryRoot('nitpicker-python-snapshot-'), 'reports');
    const out = { text: '' };

    const exitCode = await runCli({
      arguments_: ['--all', '--output', reports],
      environment: { NO_COLOR: '1' },
      currentProjectRoot: root,
      stdout: {
        write: (value) => {
          out.text += value;
        },
      },
      stderr: { write: () => undefined },
    });

    expect(exitCode).toBe(1);
    expect(out.text.split('\n')[0]).toBe(
      "Format with ruff: ruff format --isolated --target-version py38 --line-length 88 --config 'format.quote-style = \"double\"' --config 'indent-width = 4' .",
    );
    expect(maskedDiagnostics(out.text.replace(/^Format with ruff: .*\n/, ''))).toBe(
      [
        '',
        'Quality snapshot summary',
        '✖ 1 enforceable finding',
        '  ruff/F401: `os` imported but unused.',
        '    src/demo/a.py:1:1',
        '    If this is intended, add {"rule":"F401","paths":["src/demo/a.py"],"reason":"..."} to "python.exceptions" in nitpicker.config.json.',
        'Design notes for review (not failing): 12 in the snapshot',
        '  coupling/coupling . dependencies summary (dependencies 0)',
        '  coupling/coupling . modules summary (modules 1)',
        '  coupling/coupling . packages summary (packages 1)',
        '  coupling/package-coupling . connectedComponents for package demo (connectedComponents 1)',
        '  coupling/package-coupling . fanIn for package demo (fanIn 0)',
        '  coupling/package-coupling . fanOut for package demo (fanOut 0)',
        '  coupling/package-coupling . internalEdges for package demo (internalEdges 0)',
        '  coupling/package-coupling . largestComponentShare for package demo (largestComponentShare 1)',
        '  coupling/package-coupling . modules for package demo (modules 1)',
        '  coupling/module-coupling src/demo/a.py fanIn for src/demo/a.py (fanIn 0)',
        `  … 2 more; see ${path.join(reports, 'report.txt')}`,
        'By analyzer:',
        '  python: 1 enforceable, 12 descriptive',
        '  2 analyzers ran clean',
        'Full diagnostics: <path>',
        '',
      ].join('\n'),
    );
  });
  it('keeps the other findings when pytest tests fail, and names the failing tests as a tool error', async () => {
    const root = pythonRepository({ 'tests/conftest.py': '' });
    writeFiles(root, {
      'test-exit.txt': '1\n',
      'violations.txt': `${LEGACY_VIOLATION}F841|src/demo/a.py|unused variable\n`,
    });
    commit(root, 'break a test and add a finding');

    const result = await run(root);

    expect(result.exitCode, result.text).toBe(1);
    expect(result.json('tool-errors.json')).toEqual([
      {
        tool: 'tests',
        snapshot: 'head',
        rule: 'tests-failed',
        path: '.',
        message: [
          '1 test fails; the static analyzers ran, and coverage and CRAP come from the tests that ran. ' +
            'Fix the tests and rerun:',
          '  tests/test_greet.py > test_greet: assert False',
          'Mutation testing (mutmut) leaves out the test modules tests/test_greet.py.',
        ].join('\n'),
      },
    ]);
    const ruff = listOf(result.json('new-findings.json')).filter(
      (entry) => fieldOf(entry, 'tool') === 'ruff',
    );
    expect(pickFields(ruff, 'rule', 'path').map((pair) => pair.join(' '))).toEqual([
      'F841 src/demo/a.py',
    ]);
  });
  it('exits 1 and leads the summary with failing tests that are the only problem', async () => {
    const root = pythonRepository({ 'tests/conftest.py': '' });
    writeFiles(root, { 'test-exit.txt': '1\n' });
    commit(root, 'break a test');

    const result = await run(root);
    const lines = result.output.out.split('\n');

    expect(result.exitCode, result.text).toBe(1);
    expect(enforceableFindings(result.json('new-findings.json'))).toEqual([]);
    expect(lines[lines.indexOf('Quality gate summary') + 1]).toBe(
      '✖ 1 test fails; the static analyzers ran, and coverage and CRAP come from the tests that ran. ' +
        'Fix the tests and rerun:',
    );
  });
});
