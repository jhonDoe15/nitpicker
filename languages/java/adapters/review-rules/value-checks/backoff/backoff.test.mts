import { describe, expect, it } from 'vitest';
import { namesOf } from '../../test-support/check-runner.mts';
import { valueCheckMessage } from '../value-checks.mts';
import { BACKOFF_RULE } from '../../../../catalog/rules/review-rule-names.mts';

const names = namesOf(BACKOFF_RULE);

function message(kotlin: boolean) {
  const row = { rule: BACKOFF_RULE, file: 'A.java', line: 1, data: { name: 'attempt' } };
  return valueCheckMessage({ ...row, kotlin });
}

describe('BackoffShiftOverflow in Java', () => {
  it('reports a shift clamped only to the type width', () => {
    expect(
      names(
        [
          'long delay(long base, long max, int attempt) {',
          'return Math.min(Math.max(base * (1L << Math.min(attempt, 62)), 1), max); }',
        ].join(' '),
      ),
    ).toEqual(['attempt']);
  });

  it('reports an unbounded shift of a retry counter', () => {
    expect(names('long delay(long base, int retries) { return base * (1L << retries); }')).toEqual([
      'retries',
    ]);
    expect(names('long delay(long base, int retries) { return (1 << retries) * base; }')).toEqual([
      'retries',
    ]);
  });

  it('leaves a small cap, a comparison and unrelated shifts', () => {
    expect(
      names(
        [
          'long a(long base, int attempt) { return base * (1L << Math.min(attempt, 20)); }',
          'long b(long base, long max, int attempt) { if (attempt >= 63) { return max; }',
          'return base * (1L << attempt); }',
          'long c(long width, int bits) { return width * (1L << bits); }',
          'long d(long base) { return base * (1L << 4); }',
        ].join('\n'),
      ),
    ).toEqual([]);
  });
});

describe('BackoffShiftOverflow in Kotlin', () => {
  it('reports shl of an attempt count', () => {
    expect(
      names('fun delay(base: Long, attempt: Int): Long = base * (1L shl attempt)', {
        kotlin: true,
      }),
    ).toEqual(['attempt']);
  });
});

describe('BackoffShiftOverflow outside a product and its message', () => {
  it('leaves a shift that is not part of a parenthesised product', () => {
    expect(names('long delay(long base, int attempt) { return 1L << attempt; }')).toEqual([]);
  });

  it('writes the shift the way the language does', () => {
    expect(message(false)).toBe(
      'The delay is multiplied by `1 << attempt`, but nothing keeps `attempt` below about ' +
        '30, so for a large attempt count the product overflows and the delay turns negative ' +
        'or small; cap the exponent, or use `Math.multiplyExact` and fall back to the maximum ' +
        'delay.',
    );
    expect(message(true)).toBe(
      'The delay is multiplied by `1 shl attempt`, but nothing keeps `attempt` below about ' +
        '30, so for a large attempt count the product overflows and the delay turns negative ' +
        'or small; cap the exponent, or use `Math.multiplyExact` and fall back to the maximum ' +
        'delay.',
    );
  });
});
