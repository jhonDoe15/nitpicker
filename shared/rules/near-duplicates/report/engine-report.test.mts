import { afterEach, describe, expect, it, vi } from 'vitest';
import { withEngineNoticesSync } from '../../../engine/notices/notice-scope.mts';
import { COPIES } from '../../../near-duplicates/test-support/copies.mts';
import { javascriptUnits } from '../../../near-duplicates/test-support/javascript.mts';
import type { FactUnit } from '../../facts/typed/fact-types.mts';
import { nearDuplicateFindings, nearDuplicateMatches } from '../near-duplicates.mts';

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

  it('leaves the extraction fixes no pair of an excepted file', () => {
    const found = nearDuplicateMatches(units, {
      isExcepted: (_rule, file) => file === 'src/rows.js',
    });

    const files = found.flatMap(({ pair }) => pair.map(({ file }) => file));
    expect(new Set(files)).toEqual(new Set(['src/orders.js']));
  });
});
