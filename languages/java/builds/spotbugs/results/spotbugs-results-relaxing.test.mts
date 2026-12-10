import { describe, expect, it } from 'vitest';
import { spotbugsResultOf } from './spotbugs-results.mts';

const TIGHTENS = 'NP_METHOD_PARAMETER_TIGHTENS_ANNOTATION';
const RELAXING = 'NP_METHOD_RETURN_RELAXING_ANNOTATION';

describe('spotbugsResultOf for an override that changes nullness marks', () => {
  it.each([
    [1, 'o', 'p.Bridges$GS.g(Object)#o'],
    [2, '?', 'p.Bridges$GS.g(Object)#?'],
  ])(
    'places a tightened parameter of priority %s on the parameter',
    (priority, name, qualified) => {
      const result = spotbugsResultOf({
        file: '/src/p/Bridges.java',
        rule: TIGHTENS,
        line: 7,
        message: '',
        symbol: `variable:${qualified}`,
        priority,
        arguments: ['p.Bridges$GS.g(Object)', name === '?' ? '$L1' : name],
      });

      expect(result.level).toBe('note');
      expect(result.message.text).toBe('Method tightens nullness annotation on parameter');
      expect(result.locations[0].logicalLocations).toStrictEqual([
        { name, kind: 'variable', fullyQualifiedName: qualified },
      ]);
    },
  );

  it('places a relaxed result on the method and leaves out the line of a method without code', () => {
    const result = spotbugsResultOf({
      file: '/src/p/Shapes.java',
      rule: RELAXING,
      line: 0,
      message: '',
      symbol: 'function:p.Shapes$J.j()',
      priority: 1,
      arguments: ['p.Shapes$J.j()'],
    });

    expect(result.level).toBe('note');
    expect(result.message).toStrictEqual({
      id: 'default',
      text: 'Method relaxes nullness annotation on return value',
      arguments: ['p.Shapes$J.j()'],
    });
    expect(result.locations[0].physicalLocation).toStrictEqual({
      artifactLocation: { uri: 'p/Shapes.java' },
    });
    expect(result.locations[0].logicalLocations).toStrictEqual([
      { name: 'j()', kind: 'function', fullyQualifiedName: 'p.Shapes$J.j()' },
    ]);
  });
});
