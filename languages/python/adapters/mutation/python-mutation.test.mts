import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../shared/values/readers.mts';
import {
  callsLog,
  contextFor,
  mutantsData,
  mutmutCalls,
  project,
} from '../test-support/mutmut-project.mts';
import type { ToolContext } from '../test-support/typed/tool-context.mts';
import {
  restoreTemporaryState,
  setEnvironment,
} from '../execution/test-support/python-tools-project.mts';
import type { IngestedFinding } from '../../ingest/typed/ingest-types.mts';
import { MUTATION_FAILED_RULE, mutationFindings as untypedFindings } from './python-mutation.mts';
import { MUTATION_SKIPPED_RULE } from './test-run/python-mutation-runner.mts';
import { section } from './test-support/mutmut-section.mts';
import { NOTHING_COLLECTED, uncheckedData } from './test-support/nothing-collected.mts';
import { failureOf } from '../test-support/runs/failure-of.mts';

const mutationFindings: (context: ToolContext, platform?: NodeJS.Platform) => IngestedFinding[] =
  untypedFindings;

afterEach(restoreTemporaryState);

const read = (root: string, file: string): string => readFileSync(path.join(root, file), 'utf8');

const summaries = (findings: readonly IngestedFinding[]) =>
  findings
    .filter(({ rule }) => rule === 'mutation-summary')
    .map(({ identity, metric }) => `${identity}=${String(metric?.value)}`);

describe('running mutmut', () => {
  it('turns what mutmut left in mutants/ into findings and cleans the head snapshot', () => {
    const root = project({ 'mutants-data.json': mutantsData(0, 1) });

    const findings = mutationFindings(contextFor(root));

    expect(findings.filter(({ rule }) => rule === 'mutant-survived')).toEqual([
      {
        tool: 'mutmut',
        rule: 'mutant-survived',
        path: 'src/demo/a.py',
        identity: 'value|1→2#1',
        message:
          'Survived number: replacing `1` with `2` fails no test. Add an assertion that would. If no input can tell the two apart, simplify the code so this mutant disappears.',
        allowedForm:
          'Add an assertion that would. If no input can tell the two apart, simplify the code so this mutant disappears.',
        classification: 'enforceable',
        symbol: 'value',
        anchor: { key: 'mutant:1→2|486d9affb60dbb0063b03d8e', requireUnchangedLine: true },
        location: { line: 2 },
      },
    ]);
    expect(summaries(findings)).toEqual(['status:Survived=1', 'status:Killed=1']);
    expect(existsSync(path.join(root, 'mutants'))).toBe(false);
    expect(read(root, 'pyproject.toml')).toBe(`\n${section(['src'])}`);
  });

  it('runs mutmut once, from the snapshot, with the snapshot sources first on PYTHONPATH', () => {
    const calls = callsLog();
    const root = project();

    mutationFindings(contextFor(root));

    expect(mutmutCalls(calls)).toEqual([
      {
        tool: 'mutmut',
        args: ['run'],
        cwd: root,
        pythonPath: path.join(root, 'src'),
      },
    ]);
  });

  it('keeps mutants/ of a base snapshot for the head run', () => {
    const root = project({ 'mutants-data.json': mutantsData(0) });

    mutationFindings(contextFor(root, { snapshot: 'base' }));

    expect(existsSync(path.join(root, 'mutants/src/demo/a.py.meta'))).toBe(true);
  });

  it('removes mutants/ of a head snapshot even when the run failed', () => {
    const root = project({ 'mutants-data.json': mutantsData(0), 'mutmut-exit.txt': '2\n' });

    expect(() => mutationFindings(contextFor(root))).toThrow('mutmut run exited 2');

    expect(existsSync(path.join(root, 'mutants'))).toBe(false);
  });

  it('starts from scratch even if the snapshot holds an old mutants/', () => {
    const root = project({ 'mutants/stale.meta': '{}' });

    expect(mutationFindings(contextFor(root))).toEqual([]);
  });

  it('runs mutmut single-process when pytest has xdist, since mutmut cannot take the -n of the ini addopts', () => {
    const calls = callsLog();
    const root = project({ 'xdist.txt': '' });

    mutationFindings(contextFor(root));

    expect(mutmutCalls(calls)[0]?.['pytestAddopts']).toBe('-n0');
  });

  it('keeps the PYTEST_ADDOPTS of the caller, without the options that let a failing run pass, and puts -n0 after them', () => {
    const calls = callsLog();
    setEnvironment('PYTEST_ADDOPTS', undefined);
    const root = project({ 'xdist.txt': '' });

    mutationFindings(contextFor(root, { pytestAddopts: '-x --lf' }));

    expect(mutmutCalls(calls)[0]?.['pytestAddopts']).toBe('--lf -n0');
  });

  it('leaves PYTEST_ADDOPTS alone without xdist', () => {
    const calls = callsLog();
    setEnvironment('PYTEST_ADDOPTS', undefined);
    const root = project();

    mutationFindings(contextFor(root));

    expect(mutmutCalls(calls)[0]?.['pytestAddopts']).toBeUndefined();
  });

  it('does not run on Windows and says so with a descriptive note', () => {
    const calls = callsLog();
    const root = project();

    expect(mutationFindings(contextFor(root), 'win32')).toEqual([
      {
        tool: 'mutmut',
        rule: MUTATION_SKIPPED_RULE,
        path: '.',
        identity: 'windows',
        message:
          'Mutation testing was skipped: mutmut needs POSIX fork and does not run on native Windows. Run nitpicker inside WSL to enable it. To run without mutation testing, add "mutation" to "disable" in nitpicker.config.json.',
        classification: 'descriptive',
      },
    ]);
    expect(calls()).toEqual([]);
  });

  it('reports a mutmut run that fails as a mutation failure with its output', () => {
    const root = project({ 'mutants-data.json': mutantsData(0), 'mutmut-exit.txt': '2\n' });

    const failure = failureOf(() => {
      mutationFindings(contextFor(root));
    });

    expect(fieldOf(failure, 'rule')).toBe(MUTATION_FAILED_RULE);
    expect(fieldOf(failure, 'message')).toBe(
      'mutmut run exited 2 in the virtualenv environment:\nFailed to run clean test',
    );
  });

  it('does not retry a run that failed for another reason than the tests', () => {
    const calls = callsLog();
    const root = project({ 'mutmut-exit.txt': '2\n', 'mutmut-output.txt': 'Segmentation fault\n' });

    expect(() => mutationFindings(contextFor(root))).toThrow(
      'mutmut run exited 2 in the virtualenv environment:\nSegmentation fault',
    );
    expect(mutmutCalls(calls)).toHaveLength(1);
  });

  it('points to also_copy when mutmut cannot collect its stats', () => {
    const root = project({
      'mutmut-exit.txt': '1\n',
      'mutmut-output.txt':
        'FileNotFoundError: data.txt\nfailed to collect stats. runner returned 1\n',
    });

    const failure = failureOf(() => {
      mutationFindings(contextFor(root));
    });

    expect(fieldOf(failure, 'rule')).toBe(MUTATION_FAILED_RULE);
    expect(fieldOf(failure, 'message')).toBe(
      'mutmut run exited 1 in the virtualenv environment:\nFileNotFoundError: data.txt\nfailed to collect stats. runner returned 1\nIf the tests read files outside the source roots, list them under "also_copy" in [tool.mutmut] of pyproject.toml.',
    );
  });

  it('says so when pytest collected no test instead of returning nothing', () => {
    const root = project(NOTHING_COLLECTED);

    expect(mutationFindings(contextFor(root))).toEqual([
      {
        tool: 'mutmut',
        rule: MUTATION_SKIPPED_RULE,
        path: '.',
        identity: 'no-tests-collected',
        message:
          'Mutation testing was skipped: pytest, which mutmut runs the tests with, collected no test in its copy of the project. If the tests live outside the copied directories, list them under "also_copy" in [tool.mutmut] of pyproject.toml. To run without mutation testing, add "mutation" to "disable" in nitpicker.config.json.',
        classification: 'descriptive',
      },
    ]);
  });

  it('counts every mutant as uncovered when mutmut finds no test for any of them', () => {
    const root = project({
      'mutants-data.json': uncheckedData(2),
      'mutmut-exit.txt': '1\n',
    });

    const findings = mutationFindings(contextFor(root));

    expect(findings.filter(({ rule }) => rule === 'mutant-nocoverage')).toHaveLength(2);
    expect(summaries(findings)).toEqual(['status:NoCoverage=2']);
  });

  it('says where mutmut should be installed and how to turn mutation testing off', () => {
    const root = project({ 'no-mutmut.txt': '' });

    const failure = failureOf(() => {
      mutationFindings(contextFor(root));
    });

    expect(fieldOf(failure, 'rule')).toBe(MUTATION_FAILED_RULE);
    expect(fieldOf(failure, 'message')).toBe(
      'mutmut was not found in the virtualenv environment: install it there (for example as a dev dependency), or set "python.environment" to the environment that has it. To run without mutation testing, add "mutation" to "disable" in nitpicker.config.json.',
    );
  });

  it.each(['2.3.1', '4.0.0'])('refuses mutmut %s, which it cannot read', (version) => {
    const calls = callsLog();
    const root = project({ 'mutmut-version.txt': version });

    const failure = failureOf(() => {
      mutationFindings(contextFor(root));
    });

    expect(fieldOf(failure, 'rule')).toBe(MUTATION_FAILED_RULE);
    expect(fieldOf(failure, 'message')).toBe(
      `mutmut ${version} is not supported: nitpicker reads the run data of mutmut 3.x. To run without mutation testing, add "mutation" to "disable" in nitpicker.config.json.`,
    );
    expect(mutmutCalls(calls)).toEqual([]);
  });

  it('accepts any 3.x release', () => {
    const root = project({ 'mutmut-version.txt': '3.12.0rc1' });

    expect(mutationFindings(contextFor(root))).toEqual([]);
  });

  it('reports a mutmut that left no mutants directory', () => {
    const root = project();
    writeFileSync(path.join(root, '.venv/bin/mutmut'), '#!/bin/sh\nexit 0\n', { mode: 0o755 });

    expect(() => mutationFindings(contextFor(root))).toThrow(
      'mutmut finished without writing a mutants directory',
    );
  });
});
