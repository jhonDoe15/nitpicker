import { describe, expect, it } from 'vitest';
import { parseFunctions } from '../function-entries.mts';
import { MAX_COLUMN } from '../spans.mts';

const at = (line: number, column: number) => ({ line, column });
const location = (startLine: number, startColumn: number, endLine: number, endColumn: number) => ({
  start: at(startLine, startColumn),
  end: at(endLine, endColumn),
});
const span = (startLine: number, startColumn: number, endLine: number, endColumn: number) => ({
  startLine,
  startColumn,
  endLine,
  endColumn,
});

const DECL = location(1, 0, 1, 5);
const named = (loc: unknown) => ({ name: 'run', decl: DECL, loc });

describe('function map entries', () => {
  it('takes the span from loc, then decl, then line, and keeps only a non-empty name', () => {
    const functions = parseFunctions({
      0: { name: '', loc: location(1, 0, 2, 0) },
      1: { name: 7, decl: location(3, 0, 3, 4) },
      2: { line: 5 },
      3: { loc: location(7, 0, 8, 0), decl: { start: 'nowhere' } },
      4: { name: 'lost' },
      5: 'not an entry',
    });

    expect(functions).toEqual([
      { span: span(1, 0, 2, 0), spanSource: 'loc' },
      { span: span(3, 0, 3, 4), spanSource: 'decl', declarationStart: at(3, 0) },
      { span: span(5, 0, 5, MAX_COLUMN), spanSource: 'line' },
      { span: span(7, 0, 8, 0), spanSource: 'loc' },
    ]);
  });

  it('finds no functions in a map that is not an object', () => {
    expect(parseFunctions([named(DECL)])).toEqual([]);
  });

  it.each([
    ['the same name and span', { name: 'run' }, 1],
    ['no name and the same span', {}, 1],
  ])('merges entries with %s', (_case, extra, count) => {
    const entry = { ...extra, loc: location(1, 0, 2, 0) };

    expect(parseFunctions({ 0: entry, 1: entry })).toHaveLength(count);
  });

  it.each([
    ['a loc span over a decl span', named(location(1, 0, 9, 0)), { name: 'run', decl: DECL }],
    ['fewer lines', named(location(1, 0, 2, 0)), named(location(1, 0, 9, 0))],
    ['a later start', named(location(2, 0, 3, 0)), named(location(1, 0, 2, 0))],
    ['an earlier end', named(location(1, 0, 2, 0)), named(location(1, 0, 2, 8))],
    ['the loc source of one span', named(DECL), { name: 'run', decl: DECL }],
  ])('keeps the more specific of two entries for one function: %s', (_case, winner, loser) => {
    const expected = parseFunctions({ 0: winner });

    expect([
      parseFunctions({ 0: winner, 1: loser }),
      parseFunctions({ 0: loser, 1: winner }),
    ]).toEqual([expected, expected]);
  });
});
