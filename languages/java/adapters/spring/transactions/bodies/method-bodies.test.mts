import { describe, expect, it } from 'vitest';
import { bodyOf, nameAfter } from './method-bodies.mts';

describe('nameAfter', () => {
  it('finds no name before a parenthesis that no identifier precedes', () => {
    expect([nameAfter('@Transactional\n  (', 0), nameAfter('int total;', 0)]).toEqual([
      undefined,
      undefined,
    ]);
  });
});

describe('bodyOf', () => {
  it('gives an unclosed parameter list no body and an unclosed body the rest of the file', () => {
    const open = 'void run(int a {';
    const half = 'void run() { save();';

    expect([bodyOf(open, 8), bodyOf(half, 8)]).toEqual([
      { begin: 8, end: 8 },
      { begin: 11, end: half.length },
    ]);
  });
});
