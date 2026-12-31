import { describe, expect, it, vi } from 'vitest';
import { withJavascriptOracle } from '../../../engine/notices/javascript-oracle.mts';
import { COPIES } from '../../../near-duplicates/test-support/copies.mts';
import { javascriptUnits } from '../../../near-duplicates/test-support/javascript.mts';
import type { FactUnit } from '../../facts/typed/fact-types.mts';
import { nearDuplicateFindings, nearDuplicateMatches } from '../near-duplicates.mts';
import { engineReport } from './engine-report.mts';

const context = { analyzerName: 'reuse', isExcepted: () => false };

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

describe('the near-duplicate findings from the engine', () => {
  const units = [...unitsIn('src/rows.js'), ...unitsIn('src/orders.js')];

  it('match the JavaScript ones, message for message', () => {
    const expected = withJavascriptOracle(() => nearDuplicateFindings(units, context));

    expect(expected.length).toBeGreaterThan(0);
    expect(engineReport(units, context, false)).toEqual(expected);
  });

  it.each(['left-to-duplicate-clone', 'reported'] as const)(
    'give the extraction fixes the pairs that JavaScript gives them, with exact copies %s',
    (exactCopies) => {
      const options = { isExcepted: context.isExcepted, exactCopies };
      const expected = withJavascriptOracle(() => nearDuplicateMatches(units, options));
      vi.stubEnv('NITPICKER_NEAR_DUPLICATE_ENGINE', 'required');
      const found = nearDuplicateMatches(units, options);
      vi.unstubAllEnvs();

      expect(expected.some(({ finding }) => finding.run !== undefined)).toBe(true);
      expect(JSON.parse(JSON.stringify(found))).toEqual(JSON.parse(JSON.stringify(expected)));
    },
  );

  it('leave the fixes no pair of an excepted file', () => {
    vi.stubEnv('NITPICKER_NEAR_DUPLICATE_ENGINE', 'required');
    const found = nearDuplicateMatches(units, {
      isExcepted: (_rule, file) => file === 'src/rows.js',
    });
    vi.unstubAllEnvs();

    const files = found.flatMap(({ pair }) => pair.map(({ file }) => file));
    expect(new Set(files)).toEqual(new Set(['src/orders.js']));
  });

  it('fail loudly when the engine is required and its call fails', () => {
    vi.stubEnv('NITPICKER_ENGINE', process.execPath);
    vi.stubEnv('NITPICKER_NEAR_DUPLICATE_ENGINE', 'required');

    expect(() => engineReport(units, context, false)).toThrow('near-duplicate-report ended');
    vi.unstubAllEnvs();
  });

  it('are left to JavaScript when two functions have one identity', () => {
    expect(engineReport([...units, ...units], context, false)).toBeUndefined();
  });
});
