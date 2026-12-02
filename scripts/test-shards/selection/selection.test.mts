import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { TEST_FILES, suiteFlag } from '../e2e-gates.mts';
import {
  includeUnder,
  readSelection,
  selectedPlan,
  suitePlan,
  testInclude,
  verifyArguments,
} from './selection.mts';
import { temporaryRepositories } from '../../test-support/temporary-repositories.mts';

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

  it('reads files with no expected shards', () => {
    const root = repository({ 'selection.json': '{"files":["core/a.test.mts"]}' });

    expect(readSelection(path.join(root, 'selection.json'))).toEqual({
      files: ['core/a.test.mts'],
      shards: undefined,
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
    const plan = selectedPlan({
      suiteFiles: suite,
      durations,
      count: 3,
      selection: { files: ['a.test.mts', 'x.test.mts'], shards: undefined },
    });

    expect(plan.files).toEqual(['a.test.mts']);
    expect(plan.shards).toEqual([['a.test.mts'], [], []]);
    expect(plan.indices).toEqual([1]);
  });

  it('puts each selected file in exactly one shard', () => {
    const plan = selectedPlan({
      suiteFiles: suite,
      durations,
      count: 2,
      selection: { files: suite, shards: [1, 2] },
    });

    expect(plan.shards.flat().toSorted()).toEqual(suite);
    expect(plan.indices).toEqual([1, 2]);
  });

  it('fails when the shards the selecting job expects are not the ones the files fill', () => {
    expect(() =>
      selectedPlan({
        suiteFiles: suite,
        durations,
        count: 3,
        selection: { files: ['a.test.mts'], shards: [1, 2] },
      }),
    ).toThrow('expects shards [1, 2] but its files fill [1]');
  });
});

describe('suitePlan', () => {
  const durations = new Map([
    ['a.test.mts', 30],
    ['b.test.mts', 20],
  ]);
  const suiteFiles = ['a.test.mts', 'b.test.mts'];

  it('shards every file of the suite without a selection', () => {
    expect(suitePlan({ suiteFiles, durations, count: 2, selection: undefined })).toEqual({
      files: suiteFiles,
      shards: [['a.test.mts'], ['b.test.mts']],
    });
  });

  it('fails when the suite leaves a shard empty without a selection', () => {
    expect(() => suitePlan({ suiteFiles, durations, count: 3, selection: undefined })).toThrow(
      'a shard of the suite is empty',
    );
  });

  it('shards only the selected files under a selection', () => {
    const selection = { files: ['b.test.mts'], shards: undefined };

    expect(suitePlan({ suiteFiles, durations, count: 2, selection })).toEqual({
      files: ['b.test.mts'],
      shards: [['b.test.mts'], []],
      indices: [1],
    });
  });
});

describe('verifyArguments', () => {
  it('takes every argument as a suite without --selection', () => {
    expect(verifyArguments(['java', 'go'])).toEqual({
      languages: ['java', 'go'],
      selection: undefined,
    });
  });

  it('reads the selection that follows the suites', () => {
    const root = repository({ 'selection.json': '["core/a.test.mts"]' });

    expect(verifyArguments(['java', '--selection', path.join(root, 'selection.json')])).toEqual({
      languages: ['java'],
      selection: { files: ['core/a.test.mts'], shards: undefined },
    });
  });

  it('fails when --selection names no file', () => {
    expect(() => verifyArguments(['java', '--selection'])).toThrow('--selection needs a file');
  });
});

describe('testInclude', () => {
  const root = path.resolve(import.meta.dirname, '../../..');

  it('runs every test file without a selection', () => {
    expect(testInclude(root, { NITPICKER_TEST_SELECTION: '' })).toEqual({
      include: TEST_FILES,
      passWithNoTests: false,
    });
  });

  it('runs only the selected files, and passes when none are selected', () => {
    const selections = repository({
      'one.json': '["core/a.test.mts"]',
      'none.json': '[]',
    });

    expect(
      testInclude(root, { NITPICKER_TEST_SELECTION: path.join(selections, 'one.json') }),
    ).toEqual({ include: ['core/a.test.mts'], passWithNoTests: true });
    expect(
      testInclude(root, { NITPICKER_TEST_SELECTION: path.join(selections, 'none.json') }),
    ).toEqual({ include: [], passWithNoTests: true });
  });

  it('intersects the selection with the files of an enabled suite', () => {
    const checkout = repository({
      'selection.json': '["core/a.test.mts","core/go.test.mts"]',
      'core/a.test.mts': '',
      'core/go.test.mts': `const on = process.env.${suiteFlag('go')} === '1';`,
      'core/other-go.test.mts': `const on = process.env.${suiteFlag('go')} === '1';`,
    });

    expect(
      testInclude(checkout, {
        NITPICKER_TEST_SELECTION: path.join(checkout, 'selection.json'),
        [suiteFlag('go')]: '1',
      }),
    ).toEqual({ include: ['core/go.test.mts'], passWithNoTests: true });
  });
});
