import { describe, expect, it } from 'vitest';
import { spotbugsResultOf } from './spotbugs-results.mts';

const dereferenced = (priority: number) =>
  spotbugsResultOf({
    file: '/src/p/A.java',
    rule: 'RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE',
    line: 5,
    message: '',
    symbol: 'variable:p.A.f(String)#s',
    priority,
    arguments: ['s', 'line 6', 'p.A.f(String)'],
  });

describe('spotbugsResultOf for a redundant null check', () => {
  it('takes the level of a check of a dereferenced value from its priority', () => {
    expect([dereferenced(1).level, dereferenced(2).level]).toStrictEqual(['error', 'warning']);
  });

  it('places a check of a known null field on the field', () => {
    const result = spotbugsResultOf({
      file: '/src/t/F.java',
      rule: 'RCN_REDUNDANT_NULLCHECK_OF_NULL_VALUE',
      line: 7,
      message: '',
      symbol: 'member:t.F.ff',
      priority: 2,
      arguments: ['t.F.ff', 't.F.a1()'],
    });

    expect([result.level, result.locations[0].logicalLocations[0]]).toStrictEqual([
      'note',
      { name: 'F.ff', kind: 'member', fullyQualifiedName: 't.F.ff' },
    ]);
  });

  it('names a variable holding a call result under the callee and files it by the package of the code', () => {
    const result = spotbugsResultOf({
      file: '/src/p/H.java',
      rule: 'RCN_REDUNDANT_NULLCHECK_OF_NONNULL_VALUE',
      line: 13,
      message: '',
      symbol: 'variable:q.Maker.mk()#s|p@s',
      priority: 1,
      arguments: ['s', 'p.H.a1()'],
    });

    expect([
      result.level,
      result.locations[0].physicalLocation.artifactLocation.uri,
      result.locations[0].logicalLocations[0],
    ]).toStrictEqual([
      'note',
      'p/H.java',
      { name: 's', kind: 'variable', fullyQualifiedName: 'q.Maker.mk()#s' },
    ]);
  });

  it('files a check of a dereferenced value in the file of the code, under the name the engine shows', () => {
    const result = spotbugsResultOf({
      file: '/src/shop/Cart.java',
      rule: 'RCN_REDUNDANT_NULLCHECK_WOULD_HAVE_BEEN_A_NPE',
      line: 7,
      message: '',
      symbol: 'variable:shop.Cart.total(Order)#order|shop@order',
      priority: 2,
      arguments: ['order', 'line 9', 'shop.Cart.total(Order)'],
    });

    expect([
      result.level,
      result.locations[0].physicalLocation.artifactLocation.uri,
      result.locations[0].logicalLocations[0],
    ]).toStrictEqual([
      'warning',
      'shop/Cart.java',
      { name: 'order', kind: 'variable', fullyQualifiedName: 'shop.Cart.total(Order)#order' },
    ]);
  });
});
