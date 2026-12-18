import { describe, expect, it } from 'vitest';
import { spotbugsResultOf } from './spotbugs-results.mts';

const placeOf = (rule: string, symbol: string) => {
  const result = spotbugsResultOf({
    file: '/src/shop/Till.java',
    rule,
    line: 4,
    message: '',
    symbol,
    priority: 2,
    arguments: ['shop.Till.drawer', 'shop.Till.open()'],
  });
  return [
    result.locations[0].physicalLocation.artifactLocation.uri,
    result.locations[0].logicalLocations[0],
  ];
};

describe('spotbugsResultOf for a place with a shown name', () => {
  it('cuts the shown name off the place of a pattern whose table entry names no placement', () => {
    expect(
      placeOf(
        'RCN_REDUNDANT_NULLCHECK_OF_NULL_VALUE',
        'variable:shop.Till.open()#drawer|shop@drawer',
      ),
    ).toStrictEqual([
      'shop/Till.java',
      { name: 'drawer', kind: 'variable', fullyQualifiedName: 'shop.Till.open()#drawer' },
    ]);
  });

  it('files a double-checked field in the file of its class, under the name the engine shows', () => {
    expect(placeOf('DC_DOUBLECHECK', 'member:shop.Till.drawer@Till.drawer')).toStrictEqual([
      'shop/Till.java',
      { name: 'Till.drawer', kind: 'member', fullyQualifiedName: 'shop.Till.drawer' },
    ]);
  });

  it('files a field of a default-package class without a folder', () => {
    expect(placeOf('DC_PARTIALLY_CONSTRUCTED', 'member:Till.drawer@Till.drawer')[0]).toBe(
      'Till.java',
    );
  });

  it.each([
    ['the enclosing method alone', 'function:shop.Till.weigh(String)'],
    ['a shown name after it', 'function:shop.Till.weigh(String)|shop@Till.weigh(String)'],
  ])(
    'names an int compared with a long constant after the method it is in, given %s',
    (_, symbol) => {
      expect(placeOf('INT_BAD_COMPARISON_WITH_INT_VALUE', symbol)).toStrictEqual([
        'shop/Till.java',
        { name: 'weigh(String)', kind: 'function', fullyQualifiedName: 'shop.Till.weigh(String)' },
      ]);
    },
  );
});
