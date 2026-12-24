import { describe, expect, it } from 'vitest';
import { loadsAll } from './chain-reads.mts';

describe('loadsAll', () => {
  it('knows rows from findAll(), directly or through a variable, but not from a parenthesised value', () => {
    const text = 'all = rows.findAll();';

    expect([
      loadsAll(text, 'rows.findAll().stream()', text.length),
      loadsAll(text, 'all.stream()', text.length),
      loadsAll(text, '((List<Invoice>) all).stream()', text.length),
    ]).toEqual([true, true, false]);
  });
});
