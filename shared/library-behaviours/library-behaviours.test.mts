import { describe, expect, it } from 'vitest';
import BEHAVIOURS from './behaviours.json' with { type: 'json' };
import CASES from './fixtures/range-cases.json' with { type: 'json' };
import {
  behaviourAnswer,
  behavioursOfRule,
  libraryIn,
  rangeAnswer,
  ruledIds,
} from './library-behaviours.mts';

const FIND_JOINS = 'mikro-orm/find-joins-collections';
const JOINS_RULE = 'eslint/nitpicker/no-multiple-collection-joins';
const RANGE = /^(?:>=\d+\.\d+\.\d+(?: <\d+\.\d+\.\d+)?|<\d+\.\d+\.\d+)$/u;

describe('rangeAnswer', () => {
  it.each(CASES)('$version in $versions $answer', ({ versions, version, answer }) => {
    expect(rangeAnswer(versions, version ?? undefined)).toBe(answer);
  });

  it('refuses a bound it does not know', () => {
    expect(() => rangeAnswer('^6.0.0', '6.1.0')).toThrow('^6.0.0 is not a version bound');
  });
});

describe('the table of library behaviours', () => {
  it.each(Object.entries(BEHAVIOURS))('%s is complete', (_id, behaviour) => {
    expect(behaviour.versions.split(' || ').filter((range) => !RANGE.test(range))).toEqual([]);
    const lowest = [...behaviour.versions.matchAll(/>=(\S+)/gu)].map(([, version]) => version);
    expect(lowest.map((version) => rangeAnswer(behaviour.versions, version))).toEqual(
      lowest.map(() => 'holds'),
    );
    expect(['npm', 'cargo', 'maven', 'jdk', 'pypi', 'go']).toContain(behaviour.ecosystem);
    const texts = [
      behaviour.library,
      behaviour.behaviour,
      behaviour.otherwise,
      behaviour.source,
      behaviour.rules.join(''),
    ];
    expect(texts.filter((text) => text.trim() === '')).toEqual([]);
  });

  it('answers for the version of the library', () => {
    expect(libraryIn('npm', FIND_JOINS)).toBe('@mikro-orm/core');
    expect(() => libraryIn('pypi', FIND_JOINS)).toThrow('is about npm, not pypi');
    expect(behaviourAnswer(FIND_JOINS, '6.6.21')).toBe('holds');
    expect(behaviourAnswer(FIND_JOINS, '7.2.16')).toBe('differs');
    expect(behaviourAnswer(FIND_JOINS, undefined)).toBe('unknown');
  });

  it('gives the behaviours a rule depends on', () => {
    expect(behavioursOfRule(JOINS_RULE)).toEqual([BEHAVIOURS[FIND_JOINS]]);
    expect(behavioursOfRule('eslint/no-var')).toEqual([]);
    expect(ruledIds()).toContain(JOINS_RULE);
  });
});
