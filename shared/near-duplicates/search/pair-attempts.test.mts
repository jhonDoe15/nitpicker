import { describe, expect, it } from 'vitest';
import { prepareUnit, proveUnits } from '../engine.mts';
import type { SkippedPair } from '../engine.mts';
import { present } from '../tree/nodes.mts';
import type { PreparedUnit } from '../tree/tree-types.mts';
import { COPIES } from '../test-support/copies.mts';
import { javascriptUnits } from '../test-support/javascript.mts';
import { attempted } from './pair-attempts.mts';

function failWith(value: unknown): never {
  throw value;
}

describe('an attempted comparison', () => {
  const prepared = javascriptUnits(COPIES, { file: 'copies.js' })
    .filter(({ name }) => name === 'readUri' || name === 'readUrl')
    .map((unit) => prepareUnit(unit));
  const pair: [PreparedUnit, PreparedUnit] = [present(prepared[0]), present(prepared[1])];

  it.each([
    ['an error', new RangeError('too deep'), 'too deep'],
    ['a plain value', 'gave up', 'gave up'],
    ['a number', 7, '7'],
  ])('skips the pair and says why when it throws %s', (_, thrown, reason) => {
    const skipped: SkippedPair[] = [];

    expect(
      attempted(
        pair,
        (entry) => skipped.push(entry),
        () => failWith(thrown),
      ),
    ).toBeUndefined();
    expect(skipped).toEqual([{ units: ['copies.js#readUrl', 'copies.js#readUri'], reason }]);
  });

  it('returns what the comparison found without skipping the pair', () => {
    const skipped: SkippedPair[] = [];
    const finding = attempted(
      pair,
      (entry) => skipped.push(entry),
      () => proveUnits(pair),
    );

    expect([finding?.units, skipped]).toEqual([['copies.js#readUri', 'copies.js#readUrl'], []]);
  });
});
