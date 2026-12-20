import { describe, expect, it } from 'vitest';
import { latestOnly } from './latest-only.mts';

function counted(): {
  readonly calls: string[];
  readonly upper: (key: string) => { readonly text: string };
} {
  const calls: string[] = [];
  const upper = latestOnly(
    (key: string) => {
      calls.push(key);
      return { text: key.toUpperCase() };
    },
    (left, right) => left === right,
  );
  return { calls, upper };
}

describe('latestOnly', () => {
  it('answers a repeat of the latest key without computing again', () => {
    const { calls, upper } = counted();
    const first = upper('a');
    expect(upper('a')).toBe(first);
    expect(calls).toEqual(['a']);
  });

  it('keeps only the latest key', () => {
    const { calls, upper } = counted();
    upper('a');
    upper('b');
    upper('a');
    expect(calls).toEqual(['a', 'b', 'a']);
  });
});
