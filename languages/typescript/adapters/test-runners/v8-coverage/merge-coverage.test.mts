import { describe, expect, it } from 'vitest';
import { mergedCoverage } from './merge-coverage.mts';

type Place = {
  readonly start: { readonly line: number; readonly column: number };
  readonly end: { readonly line: number; readonly column: number };
};

function at(line: number, column: number): Place {
  return {
    start: { line, column },
    end: { line, column: column + 1 },
  };
}

function fn(name: string, line: number, column: number): object {
  return { name, decl: at(line, column), loc: at(line, column), line };
}

function branch(line: number, column: number): object {
  return {
    type: 'cond-expr',
    loc: at(line, column),
    locations: [at(line, column), at(line, column + 1)],
    line,
  };
}

const native = {
  path: '/p/src/pick.ts',
  statementMap: { 0: at(1, 0), 1: at(1, 13) },
  s: { 0: 1, 1: 1 },
  fnMap: { 0: fn('pick', 1, 13) },
  f: { 0: 1 },
  branchMap: { 0: branch(2, 9) },
  b: { 0: [1, 0] },
};

const rewritten = {
  path: '/p/src/pick.ts',
  statementMap: { 0: at(1, 14), 1: at(1, 0) },
  s: { 0: 2, 1: 2 },
  fnMap: { 0: fn('later', 3, 2), 1: fn('pick', 1, 14) },
  f: { 0: 2, 1: 2 },
  branchMap: { 0: branch(2, 10) },
  b: { 0: [0, 2] },
};

describe('the coverage of a file that several test processes loaded', () => {
  it('adds up the counts of the entries at the same place and keeps the entries of either', () => {
    expect(mergedCoverage(native, rewritten)).toEqual({
      path: '/p/src/pick.ts',
      statementMap: { 0: at(1, 0), 1: at(1, 13) },
      s: { 0: 3, 1: 3 },
      fnMap: { 0: fn('pick', 1, 13), 1: fn('later', 3, 2) },
      f: { 0: 3, 1: 2 },
      branchMap: { 0: branch(2, 9) },
      b: { 0: [1, 2] },
    });
  });

  it.each([
    [[1], [2, 3]],
    [[2, 3], [1]],
  ])('adds branch arms %j and %j where one process saw fewer of them', (known, next) => {
    expect(
      mergedCoverage({ ...native, b: { 0: known } }, { ...native, b: { 0: next } })['b'],
    ).toEqual({ 0: [3, 3] });
  });

  it('is the coverage of the only process that loaded it', () => {
    expect(mergedCoverage(undefined, native)).toEqual(native);
  });
});
