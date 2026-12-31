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
  related: (changed: readonly string[]) => string[],
): { check: OracleCheck; stdout: string[]; stderr: string[]; asked: string[][]; closed: string[] } {
  const stdout: string[] = [];
  const stderr: string[] = [];
  const asked: string[][] = [];
  const closed: string[] = [];
  const check: OracleCheck = {
    environment,
    loadModel: () =>
      createModel(Object.keys(files), { areas: AREAS, read: (file) => files[file] ?? '' }),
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
    expect({ queries: run.asked.length, stdout: run.stdout, stderr: run.stderr }).toEqual({
      queries: 17,
      stdout: ['25 change sets (8 select everything) checked against Vitest in 0s\n'],
      stderr: [],
    });
  });

  it('skips Vitest when every sampled change selects everything and still closes it', async () => {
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
    expect(run.stderr).toEqual([]);
    expect(run.closed).toEqual(['closed']);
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
