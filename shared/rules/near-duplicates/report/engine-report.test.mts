import { describe, expect, it } from 'vitest';
import { withJavascriptOracle } from '../../../engine/notices/javascript-oracle.mts';
import { COPIES } from '../../../near-duplicates/test-support/copies.mts';
import { javascriptUnits } from '../../../near-duplicates/test-support/javascript.mts';
import type { FactUnit } from '../../facts/typed/fact-types.mts';
import { nearDuplicateFindings } from '../near-duplicates.mts';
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

  it('are left to JavaScript when two functions have one identity', () => {
    expect(engineReport([...units, ...units], context, false)).toBeUndefined();
  });
});
