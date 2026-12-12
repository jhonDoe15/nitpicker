import { readFile } from 'node:fs/promises';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { REPOSITORY } from './areas.mts';
import {
  type SelectorEffects,
  type TestCommand,
  runInGroup,
  runSelector,
  stopGroup,
} from './cli.mts';
import type { Selection } from './select.mts';

const TWO_HOURS_MS = 2 * 60 * 60 * 1000;
const SLEEP_SECONDS = 30;
const SHELL = '/bin/sh';
const CHANGED = 'core/a.mts';
const UNIT_TEST = 'core/a.test.mts';
const JAVA_TEST = 'languages/java/x.e2e.test.mts';
const ENVIRONMENT = { PATH: '/usr/bin:/bin' };

const SELECTED: Selection = {
  mode: 'selected',
  reason: '2 of 9 test files can be affected by 1 changed files',
  unit: [UNIT_TEST, JAVA_TEST],
  e2e: { java: [JAVA_TEST], kotlin: [], python: [], go: [], rust: [] },
  why: { [UNIT_TEST]: `${CHANGED} <- ${UNIT_TEST}` },
};

const EVERYTHING: Selection = {
  mode: 'all',
  reason: 'package.json configures how every test runs',
  unit: [],
  e2e: { java: [], kotlin: [], python: [], go: [], rust: [] },
  why: {},
};

type Recorded = { selections: unknown[][]; bases: string[]; runs: unknown[]; written: string[] };

function effectsFor(selection: Selection, exitCode = 0): Recorded & { effects: SelectorEffects } {
  const recorded: Recorded = { selections: [], bases: [], runs: [], written: [] };
  const effects: SelectorEffects = {
    output: {
      write: (text) => recorded.written.push(text),
    },
    environment: ENVIRONMENT,
    changedSince: (base) => {
      recorded.bases.push(base);
      return [CHANGED];
    },
    checkout: () => [CHANGED, UNIT_TEST],
    select: (changed, checkout) => {
      recorded.selections.push([changed, checkout]);
      return selection;
    },
    runTests: async (command: TestCommand) => {
      const { NITPICKER_TEST_SELECTION: file, ...environment } = command.environment;
      const listed = file === undefined ? undefined : await readFile(file, 'utf8');
      recorded.runs.push({ ...command, environment, listed });
      return exitCode;
    },
  };
  return { ...recorded, effects };
}

describe('runSelector', () => {
  it('prints the mode, the reason, the counts and each unit test with its chain', async () => {
    const run = effectsFor(SELECTED);

    expect(await runSelector(['--changed', `${CHANGED},docs/x.md`], run.effects)).toBe(0);
    expect(run.selections).toEqual([
      [
        [CHANGED, 'docs/x.md'],
        [CHANGED, UNIT_TEST],
      ],
    ]);
    expect(run.written).toEqual([
      [
        'mode: selected',
        'reason: 2 of 9 test files can be affected by 1 changed files',
        'files: unit 2, java 1, kotlin 0, python 0, go 0, rust 0',
        `  ${CHANGED} <- ${UNIT_TEST}`,
        `  ${JAVA_TEST}`,
        '',
      ].join('\n'),
    ]);
  });

  it('lists the files of an end-to-end suite, and the selection as JSON', async () => {
    const run = effectsFor(SELECTED);

    await runSelector(['--base', 'origin/main', '--suite', 'java'], run.effects);
    await runSelector(['--base', 'origin/main', '--suite', 'unit', '--json'], run.effects);

    expect(run.bases).toEqual(['origin/main', 'origin/main']);
    expect(run.written).toEqual([
      [
        'mode: selected',
        'reason: 2 of 9 test files can be affected by 1 changed files',
        'files: unit 2, java 1, kotlin 0, python 0, go 0, rust 0',
        `  ${JAVA_TEST}`,
        '',
      ].join('\n'),
      `${JSON.stringify(SELECTED, undefined, 2)}\n`,
    ]);
  });

  it('selects for no changed file when --changed has no value', async () => {
    const run = effectsFor(EVERYTHING);

    await runSelector(['--json', '--changed'], run.effects);

    expect(run.selections).toEqual([[[], [CHANGED, UNIT_TEST]]]);
  });

  it('needs a base or a list of changed files, and a known suite', async () => {
    const run = effectsFor(SELECTED);

    await expect(runSelector(['--json'], run.effects)).rejects.toThrow(
      new Error('pass --base <ref> or --changed <file,...>'),
    );
    await expect(runSelector(['--suite', 'swift'], run.effects)).rejects.toThrow(
      new Error('--suite is unit, java, kotlin, python, go, rust'),
    );
    expect(run.selections).toEqual([]);
  });
});

describe('runSelector --run', () => {
  it('runs the unit suite on the selected files and returns its exit code', async () => {
    const run = effectsFor(SELECTED, 3);

    expect(await runSelector(['--changed', CHANGED, '--run'], run.effects)).toBe(3);
    expect(run.runs).toEqual([
      {
        file: 'npm',
        args: ['run', 'test'],
        cwd: REPOSITORY,
        environment: ENVIRONMENT,
        timeoutMs: TWO_HOURS_MS,
        listed: JSON.stringify([UNIT_TEST, JAVA_TEST]),
      },
    ]);
  });

  it('runs a whole suite with the extra arguments when everything is selected', async () => {
    const run = effectsFor(EVERYTHING);

    expect(
      await runSelector(
        ['--changed', 'package.json', '--run', '--suite', 'python', '--', '-t', 'x'],
        run.effects,
      ),
    ).toBe(0);
    expect(run.runs).toEqual([
      {
        file: 'npm',
        args: ['run', 'test:python', '--', '-t', 'x'],
        cwd: REPOSITORY,
        environment: ENVIRONMENT,
        timeoutMs: TWO_HOURS_MS,
        listed: undefined,
      },
    ]);
  });

  it('runs nothing when no test of the suite is affected', async () => {
    const run = effectsFor({ ...SELECTED, unit: [], e2e: EVERYTHING.e2e });

    expect(await runSelector(['--changed', CHANGED, '--run'], run.effects)).toBe(0);
    expect(run.runs).toEqual([]);
    expect(run.written).toEqual(['No unit test is affected.\n']);
  });
});

describe('runInGroup', () => {
  const command = { cwd: REPOSITORY, environment: ENVIRONMENT, timeoutMs: TWO_HOURS_MS };

  it('resolves the exit code of the command', async () => {
    expect(await runInGroup({ ...command, file: SHELL, args: ['-c', 'exit 3'] })).toBe(3);
  });

  it('resolves 1 for a command that cannot start', async () => {
    expect(await runInGroup({ ...command, file: 'no-such-command-here', args: [] })).toBe(1);
  });

  it('stops the group at the deadline and resolves 1', async () => {
    const started = performance.now();

    expect(
      await runInGroup({
        ...command,
        file: SHELL,
        args: ['-c', `sleep ${String(SLEEP_SECONDS)}`],
        timeoutMs: 100,
      }),
    ).toBe(1);
    expect(performance.now() - started).toBeLessThan(SLEEP_SECONDS * 1000);
  });
});

describe('stopGroup', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('signals the group of a started child, and nothing for a child that never started', () => {
    const kill = vi.spyOn(process, 'kill').mockReturnValue(true);

    stopGroup(undefined);
    stopGroup(4242);

    expect(kill.mock.calls).toEqual([[-4242, 'SIGTERM']]);
  });
});
