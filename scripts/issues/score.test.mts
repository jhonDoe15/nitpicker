import { describe, expect, it } from 'vitest';
import { effectiveSize, scoreOf } from './score.mts';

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

  it('raises a fix that leaves the code simpler and lowers one that leaves it more complex', () => {
    const labels = ['impact: medium', 'confidence: measured', 'size: S'];
    expect(scoreOf(labels, 0).score).toBeCloseTo(0.2);
    expect(scoreOf([...labels, 'code: much simpler'], 0).score).toBeCloseTo(0.8);
    expect(scoreOf([...labels, 'code: simpler'], 0).score).toBeCloseTo(0.4);
    expect(scoreOf([...labels, 'code: more complex'], 0).score).toBeCloseTo(0.1);
    expect(scoreOf([...labels, 'code: much more complex'], 0).score).toBeCloseTo(0.05);
  });

  it('takes the lowest code factor when several code labels are set', () => {
    const scored = scoreOf(
      ['impact: high', 'confidence: measured', 'size: XS', 'code: simpler', 'code: more complex'],
      0,
    );
    expect(scored.score).toBeCloseTo(0.5);
    expect([scored.missing, scored.conflicts]).toEqual([[], ['code']]);
  });
});
