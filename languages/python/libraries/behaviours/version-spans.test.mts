import { describe, expect, it } from 'vitest';
import { answerWithin, behaviourSpans } from './version-spans.mts';

const BELOW_2_6 = behaviourSpans('<2.6.0');

describe('behaviourSpans', () => {
  it('reads every range of a behaviour', () => {
    expect(behaviourSpans('<2.0.0 || >=4.4.0 <5.0.0')).toEqual([
      { from: [0, 0, 0], before: [2, 0, 0] },
      { from: [4, 4, 0], before: [5, 0, 0] },
    ]);
    expect(behaviourSpans('>=4.10.2')).toEqual([{ from: [4, 10, 2] }]);
  });
});

describe('answerWithin', () => {
  it('reads a caret on zeros as the last part written', () => {
    const below = behaviourSpans('<0.0.1');

    expect(answerWithin(below, '^0.0.0')).toBe('holds');
    expect(answerWithin(below, '^0.0')).toBe('unknown');
  });

  it.each([
    '==2.5.1',
    '== 2.5.1+cu121',
    '==2.5.1.post2',
    '==2.5',
    '==2.5.*',
    '2.5.1',
    '=2.5.1',
    '~=2.5.0',
    '~2.5',
    '~2.5.1',
    '<2.6',
    '>=2.1,<2.6',
    '>=2.1,!=2.3.0,<=2.5.1',
    '>1.13,<2',
    '^1.13',
    '^0.4.1',
  ])('%s is wholly inside', (versions) => {
    expect(answerWithin(BELOW_2_6, versions)).toBe('holds');
  });

  it.each(['==2.6.0', '==2.6.0+cpu', '>=2.6', '~=2.7', '>2.5.9,>=2.6', '^2.6', '~2.9', '^3', '~3'])(
    '%s is wholly outside',
    (versions) => {
      expect(answerWithin(BELOW_2_6, versions)).toBe('differs');
    },
  );

  it.each([
    '',
    '*',
    '>=2.0',
    '~=2.5',
    '~=2',
    '^2.5',
    '<=2.6',
    '>=2.0,<3',
    '!=2.5.0',
    '<2.6.0rc1',
    '===2.5.1',
    '^2.4 || ^2.5',
    '==2.5.1.4',
    '@ https://example.com/torch-2.5.1.whl',
    '>=3,<2',
  ])('%s says too little', (versions) => {
    expect(answerWithin(BELOW_2_6, versions)).toBe('unknown');
  });

  it('gives up at once on a long version it cannot read', () => {
    expect(answerWithin(BELOW_2_6, `2.5.1${'.a'.repeat(5000)}!`)).toBe('unknown');
  });

  it('is unknown between two ranges only when the versions touch one', () => {
    const spans = behaviourSpans('<2.0.0 || >=4.4.0 <5.0.0');
    expect(answerWithin(spans, '==3.1.0')).toBe('differs');
    expect(answerWithin(spans, '>=3.1')).toBe('unknown');
    expect(answerWithin(spans, '~=4.4')).toBe('holds');
  });
});
