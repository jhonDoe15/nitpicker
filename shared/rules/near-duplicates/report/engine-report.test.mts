import { afterEach, describe, expect, it, vi } from 'vitest';
import { withEngineNoticesSync } from '../../../engine/notices/notice-scope.mts';
import { COPIES } from '../../../near-duplicates/test-support/copies.mts';
import { javascriptUnits } from '../../../near-duplicates/test-support/javascript.mts';
import type { FactUnit } from '../../facts/typed/fact-types.mts';
import { nearDuplicateFindings, nearDuplicateMatches } from '../near-duplicates.mts';
import { make } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';

const context = { analyzerName: 'reuse', isExcepted: () => false };
const NOT_RUN = 'The near-duplicate check did not run';

function unitsIn(file: string): FactUnit[] {
  return javascriptUnits(COPIES, { file }).map(({ name, start, end, tree }) => ({
    file,
    name,
    start,
    end,
    tokens: 120,
    final: true,
    tree,
  }));
}

const units = [...unitsIn('src/rows.js'), ...unitsIn('src/orders.js')];

function run(variables: Readonly<Record<string, string>>) {
  for (const [name, value] of Object.entries(variables)) {
    vi.stubEnv(name, value);
  }
  return withEngineNoticesSync(() => nearDuplicateFindings(units, context));
}

describe('near-duplicate without a working engine', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('reports the copies with one', () => {
    const { value, runNotes, failures } = run({});

    expect(value.length).toBeGreaterThan(0);
    expect([runNotes, failures]).toEqual([[], []]);
  });

  it.each([
    ['the engine', { NITPICKER_ENGINE: 'off' }],
    ['the near-duplicate engine', { NITPICKER_NEAR_DUPLICATE_ENGINE: 'off' }],
  ])('says it did not run when %s is off', (_name, variables) => {
    const { value, runNotes, failures } = run(variables);

    expect([value, failures]).toEqual([[], []]);
    expect(runNotes.map(({ message }) => message.split(':')[0])).toEqual([NOT_RUN]);
  });

  it('reports a tool error, once, when the call fails', () => {
    const { value, failures } = run({ NITPICKER_ENGINE: process.execPath });

    expect(value).toEqual([]);
    expect(failures.map(({ identity, classification }) => [identity, classification])).toEqual([
      ['engine-unavailable:near-duplicate-report', 'tool-error'],
    ]);
  });

  it('fails loudly when the engine is required and its call fails', () => {
    expect(() =>
      run({ NITPICKER_ENGINE: process.execPath, NITPICKER_NEAR_DUPLICATE_ENGINE: 'required' }),
    ).toThrow('near-duplicate-report ended');
  });

  it('keeps two functions of one identity apart', () => {
    const twice = [...units, ...units];

    expect(run({}).value.length).toBeGreaterThan(0);
    expect(nearDuplicateFindings(twice, context).length).toBeGreaterThan(0);
  });

  it('tells the extraction fixes why they have no pairs', () => {
    vi.stubEnv('NITPICKER_ENGINE', process.execPath);
    const { matches, notes } = nearDuplicateMatches(units, { isExcepted: () => false });

    expect(matches).toEqual([]);
    expect(notes.join('')).toContain(NOT_RUN);
  });

  it('judges functions whose trees are too deep for JSON.stringify', () => {
    const value = () => make('name', [], { binding: 'bound', value: 'a', text: 'a' });
    const chain = Array.from({ length: 20_000 }, value).reduce<TreeNode>(
      (left, right) => make('binary', [left, right], { value: '+' }),
      value(),
    );
    const body = make('block', [make('return', [chain])]);
    const tree = make('function', [make('type'), make('block'), body]);
    const deep = ['left', 'right'].map((name) => ({
      file: 'src/deep.js',
      name,
      start: 1,
      end: 9,
      tokens: 120,
      final: true,
      tree,
    }));
    const { value: findings, failures } = withEngineNoticesSync(() =>
      nearDuplicateFindings(deep, context, { exactCopies: 'reported' }),
    );

    expect(() => JSON.stringify(tree)).toThrow(RangeError);
    expect([findings.length, failures]).toEqual([1, []]);
  });

  it('leaves the extraction fixes no pair of an excepted file', () => {
    const { matches: found } = nearDuplicateMatches(units, {
      isExcepted: (_rule, file) => file === 'src/rows.js',
    });

    const files = found.flatMap(({ pair }) => pair.map(({ file }) => file));
    expect(new Set(files)).toEqual(new Set(['src/orders.js']));
  });
});
