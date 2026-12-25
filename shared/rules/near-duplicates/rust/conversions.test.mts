import { describe, expect, it } from 'vitest';
import type { UnitConversion } from '../../facts/typed/fact-types.mts';
import type { NearSide } from '../near-types.mts';
import { convertsOtherTypes } from './conversions.mts';

function side(converts?: UnitConversion): NearSide {
  return {
    file: 'src/lib.rs',
    name: 'from',
    start: 1,
    end: 9,
    tokens: 90,
    final: true,
    side: 0,
    tree: { kind: 'function', children: [] },
    ...(converts === undefined ? {} : { converts }),
  };
}

function conversion(from: string, to: string, foreign = false): NearSide {
  return side({ from: { value: from, item: from }, to: { value: to, item: to }, foreign });
}

describe('two methods that convert types', () => {
  it.each([
    ['from two types', conversion('Row', 'Shop'), conversion('Form', 'Shop'), true],
    [
      'from one type into two own types',
      conversion('Row', 'Shop'),
      conversion('Row', 'City'),
      false,
    ],
    ['into two foreign types', conversion('Row', 'u8', true), conversion('Row', 'u16', true), true],
    [
      'into one own and one foreign type',
      conversion('Row', 'Shop'),
      conversion('Row', 'u8', true),
      true,
    ],
    ['between the same types', conversion('Row', 'u8', true), conversion('Row', 'u8', true), false],
    ['where only one is a conversion', conversion('Row', 'Shop'), side(), false],
    ['where neither is a conversion', side(), side(), false],
  ])('compares methods %s', (_, left, right, separate) => {
    expect([convertsOtherTypes([left, right]), convertsOtherTypes([right, left])]).toEqual([
      separate,
      separate,
    ]);
  });
});
