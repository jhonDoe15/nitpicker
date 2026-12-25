import { describe, expect, it } from 'vitest';
import ts from 'typescript';
import { normalizeTypescript } from './typescript.mts';

const OPEN = String.fromCodePoint(36, 123);
const squash = (text: string): string => text.replace(/\s+/gu, '');
const withoutRows = (text: string): string =>
  normalizeTypescript(text, 'a.ts', { ts, dropsRows: true });

describe('sources without the rows of their tables', () => {
  it.each([
    [
      'a template that only fills in names',
      'const a = [`' + OPEN + 'head} select`];',
      'const _ = 0;',
    ],
    [
      'a table whose rows build a value from data',
      "const a = [{ code: `x`, errors: list('b', 2) }, ['c', at.line(3)]];",
      'const _ = 0;',
    ],
    [
      'the rows of a table beside a row with logic',
      "const a = [{ code: list('b') }, { run: () => stop(1) }];",
      'const _ = [0, { _: () => _(0) }];',
    ],
  ])('drops %s', (_, text, expected) => {
    expect(squash(withoutRows(text))).toBe(squash(expected));
  });

  it.each([
    [
      'a template that computes',
      'const a = [`' + OPEN + 'load(b)} c`];',
      'const _ = [`' + OPEN + '_(_)}`];',
    ],
    ['a row that spreads another', 'const a = [{ ...b }];', 'const _ = [{ ..._ }];'],
    ['a call beside no row', 'const a = { b: load(c) };', 'const _ = { _: _(_) };'],
    ['a call in a plain list', 'const a = [load(b), load(c)];', 'const _ = [_(_), _(_)];'],
    [
      'a row that computes',
      'const a = [{ b: load(c + 1) }, { b: load(() => c) }];',
      'const _ = [{ _: _(_ + 0) }, { _: _(() => _) }];',
    ],
  ])('keeps %s', (_, text, expected) => {
    expect(squash(withoutRows(text))).toBe(squash(expected));
  });
});
