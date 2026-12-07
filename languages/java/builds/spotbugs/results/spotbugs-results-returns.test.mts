import { describe, expect, it } from 'vitest';
import { spotbugsResultOf } from './spotbugs-results.mts';

const FROM_RETURN = 'NP_NULL_ON_SOME_PATH_FROM_RETURN_VALUE';

describe('spotbugsResultOf for a null return value', () => {
  it('places it on the called method in the file of the reading class', () => {
    const result = spotbugsResultOf({
      file: '/src/q/H.java',
      rule: FROM_RETURN,
      line: 9,
      message: '',
      symbol: 'function:p.X.nul()|q@X.nul()',
      priority: 2,
      arguments: ['q.H.h()'],
    });

    expect([result.level, result.locations[0].physicalLocation.artifactLocation.uri]).toStrictEqual(
      ['warning', 'q/H.java'],
    );
    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'X.nul()',
      kind: 'function',
      fullyQualifiedName: 'p.X.nul()',
    });
  });

  it('places it under the class of the reading method when stored in a field', () => {
    const result = spotbugsResultOf({
      file: '/src/q/H.java',
      rule: FROM_RETURN,
      line: 9,
      message: '',
      symbol: 'member:p.X.nf',
      priority: 2,
      arguments: ['q.H.h(X)'],
    });

    expect(result.locations[0].logicalLocations[0]).toStrictEqual({
      name: 'p.X.nf',
      kind: 'member',
      fullyQualifiedName: 'q.H.nf',
    });
  });
});
