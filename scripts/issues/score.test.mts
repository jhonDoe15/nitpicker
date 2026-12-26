import { describe, expect, it } from 'vitest';
import { bucketOf, effectiveSize, LOWEST_BUCKET, scoreLabelChange, scoreOf } from './score.mts';

describe('scoreOf', () => {
  it('multiplies impact by confidence and divides by size', () => {
    expect(scoreOf(['impact: high', 'confidence: measured', 'size: XS'], 0).score).toBe(1);
    expect(scoreOf(['impact: medium', 'confidence: estimated', 'size: M'], 0).score).toBeCloseTo(
      0.07,
    );
    expect(scoreOf(['impact: small', 'confidence: guess', 'size: XL'], 0).score).toBeCloseTo(
      0.0025,
    );
    expect(
      scoreOf(['impact: negligible', 'confidence: measured', 'size: XS'], 0).score,
    ).toBeCloseTo(0.025);
  });

  it('grows the size with the log of the open blockers', () => {
    expect(effectiveSize(2, 0)).toBe(2);
    expect(effectiveSize(2, 1)).toBe(4);
    expect(effectiveSize(2, 3)).toBe(6);
    expect(scoreOf(['impact: high', 'confidence: measured', 'size: S'], 7).score).toBeCloseTo(
      0.125,
    );
  });

  it('names the missing axes and gives no score', () => {
    expect(scoreOf(['impact: high', 'lang: java'], 0)).toEqual({
      score: undefined,
      missing: ['confidence', 'size'],
      conflicts: [],
    });
  });

  it('takes the highest impact and confidence and the smallest size when labels repeat', () => {
    const scored = scoreOf(
      ['impact: small', 'impact: high', 'confidence: guess', 'size: L', 'size: S'],
      0,
    );
    expect(scored.score).toBeCloseTo(0.2);
    expect(scored.conflicts).toEqual(['impact', 'size']);
  });
});

describe('bucketOf', () => {
  it('treats each bucket as a lower bound', () => {
    expect(bucketOf(1)).toBe('score: 0.4+');
    expect(bucketOf(0.4)).toBe('score: 0.4+');
    expect(bucketOf(0.21 - 0.01)).toBe('score: 0.2+');
    expect(bucketOf(0.0999)).toBe('score: 0.07+');
    expect(bucketOf(0.3)).toBe('score: 0.28+');
    expect(bucketOf(0.14)).toBe('score: 0.14+');
    expect(bucketOf(0.0175)).toBe('score: 0.0175+');
    expect(bucketOf(0.0174)).toBe(LOWEST_BUCKET);
    expect(bucketOf(0)).toBe(LOWEST_BUCKET);
    expect(bucketOf(-1)).toBe(LOWEST_BUCKET);
  });
});

describe('scoreLabelChange', () => {
  it('swaps a stale bucket and leaves a current one alone', () => {
    expect(scoreLabelChange(['score: 0.05+', 'size: L'], 0.025)).toEqual({
      add: ['score: 0.025+'],
      remove: ['score: 0.05+'],
    });
    expect(scoreLabelChange(['score: 0.28+'], 0.3)).toEqual({ add: [], remove: [] });
  });

  it('drops every score label when no score can be computed', () => {
    expect(scoreLabelChange(['score: 0.2+', 'score: 0.1+'], undefined)).toEqual({
      add: [],
      remove: ['score: 0.2+', 'score: 0.1+'],
    });
  });
});
