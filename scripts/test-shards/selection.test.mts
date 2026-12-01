import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { TEST_FILES } from './e2e-gates.mts';
import { includeUnder, readSelection, selectedPlan } from './selection.mts';
import { temporaryRepositories } from '../test-support/temporary-repositories.mts';

const repository = temporaryRepositories('nitpicker-selection-');

describe('readSelection', () => {
  it('reads a plain list of files', () => {
    const root = repository({ 'selection.json': '["core/a.test.mts"]' });

    expect(readSelection(path.join(root, 'selection.json'))).toEqual({
      files: ['core/a.test.mts'],
      shards: undefined,
    });
  });

  it('reads the files and the expected shards of a selecting job', () => {
    const root = repository({ 'selection.json': '{"files":["core/a.test.mts"],"shards":[1,3]}' });

    expect(readSelection(path.join(root, 'selection.json'))).toEqual({
      files: ['core/a.test.mts'],
      shards: [1, 3],
    });
  });

  it('rejects entries that are not file paths', () => {
    const root = repository({ 'selection.json': '[1]' });

    expect(() => readSelection(path.join(root, 'selection.json'))).toThrow('must list file paths');
  });
});

describe('includeUnder', () => {
  const selection = {
    files: ['core/a.test.mts', 'core/b.test.mts', 'README.md'],
    shards: undefined,
  };

  it('keeps the usual include list without a selection', () => {
    expect(includeUnder([], undefined, TEST_FILES)).toEqual(TEST_FILES);
    expect(includeUnder(['core/a.test.mts'], undefined, TEST_FILES)).toEqual(['core/a.test.mts']);
  });

  it('runs the selected test files when no suite is enabled', () => {
    expect(includeUnder([], selection, TEST_FILES)).toEqual(['core/a.test.mts', 'core/b.test.mts']);
  });

  it('runs the files of the enabled suite that the selection names', () => {
    expect(includeUnder(['core/b.test.mts', 'core/c.test.mts'], selection, TEST_FILES)).toEqual([
      'core/b.test.mts',
    ]);
    expect(includeUnder(['core/c.test.mts'], selection, TEST_FILES)).toEqual([]);
  });
});

describe('selectedPlan', () => {
  const durations = new Map([
    ['a.test.mts', 30],
    ['b.test.mts', 20],
    ['c.test.mts', 10],
  ]);
  const suite = ['a.test.mts', 'b.test.mts', 'c.test.mts', 'd.test.mts'];

  it('shards the suite files that the selection names, leaving some shards empty', () => {
    const plan = selectedPlan(suite, durations, 3, {
      files: ['a.test.mts', 'x.test.mts'],
      shards: undefined,
    });

    expect(plan.files).toEqual(['a.test.mts']);
    expect(plan.shards).toEqual([['a.test.mts'], [], []]);
    expect(plan.indices).toEqual([1]);
  });

  it('puts each selected file in exactly one shard', () => {
    const plan = selectedPlan(suite, durations, 2, { files: suite, shards: [1, 2] });

    expect(plan.shards.flat().toSorted()).toEqual(suite);
    expect(plan.indices).toEqual([1, 2]);
  });

  it('fails when the shards the selecting job expects are not the ones the files fill', () => {
    expect(() =>
      selectedPlan(suite, durations, 3, { files: ['a.test.mts'], shards: [1, 2] }),
    ).toThrow('expects shards [1, 2] but its files fill [1]');
  });
});

describe('the Vitest configuration', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
    vi.resetModules();
  });

  async function includeOf(environment: Readonly<Record<string, string>>): Promise<unknown> {
    vi.resetModules();
    for (const [name, value] of Object.entries(environment)) {
      vi.stubEnv(name, value);
    }
    const { default: config } = await import('../../vitest.config.mts');
    return { include: config.test?.include, passWithNoTests: config.test?.passWithNoTests };
  }

  it('runs every test file without a selection', async () => {
    expect(await includeOf({ NITPICKER_TEST_SELECTION: '' })).toEqual({
      include: TEST_FILES,
      passWithNoTests: false,
    });
  });

  it('runs only the selected files, and passes when none are selected', async () => {
    const root = repository({
      'one.json': '["core/a.test.mts"]',
      'none.json': '[]',
    });

    expect(await includeOf({ NITPICKER_TEST_SELECTION: path.join(root, 'one.json') })).toEqual({
      include: ['core/a.test.mts'],
      passWithNoTests: true,
    });
    expect(await includeOf({ NITPICKER_TEST_SELECTION: path.join(root, 'none.json') })).toEqual({
      include: [],
      passWithNoTests: true,
    });
  });

  it('intersects the selection with the files of an enabled suite', async () => {
    const root = repository({ 'selection.json': '["core/a.test.mts"]' });

    expect(
      await includeOf({
        NITPICKER_TEST_SELECTION: path.join(root, 'selection.json'),
        NITPICKER_GO_E2E: '1',
      }),
    ).toEqual({ include: [], passWithNoTests: true });
  });
});
