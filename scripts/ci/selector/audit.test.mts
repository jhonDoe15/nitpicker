import { describe, expect, it } from 'vitest';
import { type Areas } from './areas.mts';
import { type OracleCheck, checkAgainstVitest, staleGatesIn } from './audit.mts';
import { createModel } from './model.mts';

const AREAS: Areas = { runAll: [], runAllRoots: [], setupFiles: {}, rules: [] };
const SOURCE = 'core/a.mts';
const TEST = 'core/a.test.mts';
const ORPHAN = 'core/orphan.mts';
const GHOST = 'core/ghost.test.mts';
const FILES: Readonly<Record<string, string>> = {
  [SOURCE]: '',
  [TEST]: "import './a.mts';",
  [ORPHAN]: '',
};

function checkOf(
  files: Readonly<Record<string, string>>,
  environment: NodeJS.ProcessEnv,
  related: (changed: readonly string[]) => string[] | Promise<string[]>,
  areas: Areas = AREAS,
): { check: OracleCheck; stdout: string[]; stderr: string[]; asked: string[][]; closed: string[] } {
  const stdout: string[] = [];
  const stderr: string[] = [];
  const asked: string[][] = [];
  const closed: string[] = [];
  const check: OracleCheck = {
    environment,
    loadModel: () => createModel(Object.keys(files), { areas, read: (file) => files[file] ?? '' }),
    openOracle: () =>
      Promise.resolve({
        related: (changed) => {
          asked.push([...changed]);
          return Promise.resolve(related(changed));
        },
        close: () => {
          closed.push('closed');
          return Promise.resolve();
        },
      }),
    stdout: { write: (text) => stdout.push(text) },
    stderr: { write: (text) => stderr.push(text) },
  };
  return { check, stdout, stderr, asked, closed };
}

describe('checkAgainstVitest', () => {
  it('reports each test Vitest relates to a change set that our selection leaves out', async () => {
    const run = checkOf(FILES, { NITPICKER_VERIFY_SAMPLE: '6', NITPICKER_VERIFY_SEED: '3' }, () => [
      GHOST,
    ]);
    const missed = (changed: string) =>
      `MISSED ${GHOST}: Vitest relates it to [${changed}]; our selection leaves it out (our closure of it holds 0 files)\n`;

    expect(await checkAgainstVitest(run.check)).toBe(1);
    expect(run.asked).toEqual([[SOURCE, TEST, SOURCE], [TEST], [TEST], [TEST]]);
    expect(run.stdout).toEqual([
      '6 change sets (2 select everything) checked against Vitest in 0s\n',
    ]);
    expect(run.stderr).toEqual([
      missed(`${SOURCE}, ${TEST}, ${SOURCE}`),
      missed(TEST),
      missed(TEST),
      missed(TEST),
    ]);
    expect(run.closed).toEqual(['closed']);
  });

  it('passes with the default sample when Vitest relates only tests we select', async () => {
    const run = checkOf(FILES, {}, () => [TEST]);

    expect(await checkAgainstVitest(run.check)).toBe(0);
    expect({ sets: run.asked.length, stdout: run.stdout, stderr: run.stderr }).toEqual({
      sets: 17,
      stdout: ['25 change sets (8 select everything) checked against Vitest in 0s\n'],
      stderr: [],
    });
  });

  it('never asks Vitest about changes that select everything and still closes the oracle', async () => {
    const run = checkOf(
      { [ORPHAN]: '', 'spec/a.test.mts': '' },
      { NITPICKER_VERIFY_SAMPLE: '2', NITPICKER_VERIFY_SEED: '1' },
      () => [GHOST],
    );

    expect(await checkAgainstVitest(run.check)).toBe(0);
    expect(run.asked).toEqual([]);
    expect(run.stdout).toEqual([
      '2 change sets (2 select everything) checked against Vitest in 0s\n',
    ]);
    expect(run.stderr).toEqual([]);
    expect(run.closed).toEqual(['closed']);
  });

  it('samples an empty path where the sampled tests reach no code', async () => {
    const run = checkOf(
      { [SOURCE]: '' },
      { NITPICKER_VERIFY_SAMPLE: '2', NITPICKER_VERIFY_SEED: '1' },
      () => [],
    );

    expect(await checkAgainstVitest(run.check)).toBe(0);
    expect(run.asked).toEqual([]);
    expect(run.stdout).toEqual([
      '2 change sets (2 select everything) checked against Vitest in 0s\n',
    ]);
  });

  it.each([
    { reason: 'test configuration', source: '', areas: { ...AREAS, runAll: [SOURCE] } },
    {
      reason: 'computed imports',
      source: 'export const load = (name) => import(name);',
      areas: AREAS,
    },
  ])('skips Vitest when $reason forces every test to run', async ({ source, areas }) => {
    const run = checkOf(
      { [SOURCE]: source, 'spec/a.test.mts': "import '../core/a.mts';" },
      { NITPICKER_VERIFY_SAMPLE: '3', NITPICKER_VERIFY_SEED: '3' },
      () => [GHOST],
      areas,
    );

    expect(await checkAgainstVitest(run.check)).toBe(0);
    expect(run.asked).toEqual([]);
    expect(run.stdout).toEqual([
      '3 change sets (3 select everything) checked against Vitest in 0s\n',
    ]);
    expect(run.stderr).toEqual([]);
    expect(run.closed).toEqual(['closed']);
  });

  it('propagates a rejected Vitest query and closes the oracle exactly once', async () => {
    const failure = new Error('Vitest could not read its module graph');
    const run = checkOf(FILES, { NITPICKER_VERIFY_SAMPLE: '6', NITPICKER_VERIFY_SEED: '3' }, () =>
      Promise.reject(failure),
    );

    await expect(checkAgainstVitest(run.check)).rejects.toBe(failure);
    expect(run.asked).toEqual([[SOURCE, TEST, SOURCE]]);
    expect(run.stdout).toEqual([]);
    expect(run.stderr).toEqual([]);
    expect(run.closed).toEqual(['closed']);
  });

  it('finishes each query before starting the next and closes only after the last answer', async () => {
    const answer = Promise.withResolvers<string[]>();
    const started = Promise.withResolvers<undefined>();
    const run = checkOf(FILES, { NITPICKER_VERIFY_SAMPLE: '2', NITPICKER_VERIFY_SEED: '3' }, () => {
      started.resolve(undefined);
      return answer.promise;
    });
    const finished = checkAgainstVitest(run.check);

    await started.promise;
    expect(run.asked).toEqual([[SOURCE, TEST, SOURCE]]);
    expect(run.closed).toEqual([]);
    answer.resolve([TEST]);

    expect(await finished).toBe(0);
    expect(run.asked).toEqual([[SOURCE, TEST, SOURCE], [TEST]]);
    expect(run.closed).toEqual(['closed']);
    expect(run.stderr).toEqual([]);
  });
});

describe('staleGatesIn', () => {
  it('finds no stale gate in areas that gate no language', () => {
    const model = createModel(Object.keys(FILES), {
      areas: AREAS,
      read: (file) => FILES[file] ?? '',
    });

    expect(staleGatesIn(model)).toEqual([]);
  });
});
