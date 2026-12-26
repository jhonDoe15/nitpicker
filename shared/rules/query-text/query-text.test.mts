import { describe, expect, it } from 'vitest';
import { OPAQUE, queryProblemMessage, queryTextProblem, runTogether } from './query-text.mts';

describe('queryTextProblem', () => {
  it('finds an operator with no operand', () => {
    expect(queryTextProblem(' AND group_id LIKE ', { complete: true })?.kind).toBe('operand');
    expect(queryTextProblem('SELECT * FROM t WHERE a = ', { complete: true })?.kind).toBe(
      'operand',
    );
    expect(queryTextProblem('SELECT * FROM t WHERE a = AND b = 1', { complete: false })?.kind).toBe(
      'operand',
    );
    expect(queryTextProblem('SELECT * FROM t WHERE a IN ', { complete: true })?.kind).toBe(
      'operand',
    );
  });

  it('accepts operators followed by a value, a placeholder or more text', () => {
    expect(queryTextProblem(' AND group_id LIKE ? ', { complete: true })).toBeUndefined();
    expect(
      queryTextProblem(`SELECT * FROM t WHERE a = ${OPAQUE}`, { complete: true }),
    ).toBeUndefined();
    expect(queryTextProblem('SELECT * FROM t WHERE a = ', { complete: false })).toBeUndefined();
    expect(queryTextProblem('SELECT a >= 1 FROM t', { complete: true })).toBeUndefined();
    expect(queryTextProblem('hello world =', { complete: true })).toBeUndefined();
    const prose = 'where criteria is being ignored as this version of the library is too old =';
    expect(queryTextProblem(prose, { complete: true })).toBeUndefined();
  });

  it('compares the columns and values of an insert', () => {
    const text = 'INSERT INTO lock_table (a, b, c) VALUES (?, ?)';
    expect(queryTextProblem(text, { complete: true })).toEqual({
      kind: 'count',
      columns: 3,
      values: 2,
    });
    expect(
      queryTextProblem('INSERT INTO t (a, b) VALUES (?, now())', { complete: true }),
    ).toBeUndefined();
    expect(
      queryTextProblem('INSERT INTO t (a, b) VALUES (?, f(?, ?))', { complete: true }),
    ).toBeUndefined();
    expect(
      queryTextProblem("INSERT INTO t (a, b) VALUES ('[1,2]', '(x), y')", { complete: true }),
    ).toBeUndefined();
    expect(
      queryTextProblem(`INSERT INTO t (a, b) VALUES (${OPAQUE})`, { complete: true }),
    ).toBeUndefined();
  });
});

describe('runTogether', () => {
  it('finds a keyword glued to a neighbour', () => {
    expect(runTogether('SELECT * FROM t', 'WHERE a = ?')?.kind).toBe('joined');
    expect(runTogether('if x then', "redis.call('get')")?.kind).toBe('joined');
    expect(runTogether('SELECT * FROM t WHERE', 'a = ?')?.kind).toBe('joined');
  });

  it('accepts a space on either side and unrelated words', () => {
    expect(runTogether('SELECT * FROM t ', 'WHERE a = ?')).toBeUndefined();
    expect(runTogether('SELECT * FROM t', ' WHERE a = ?')).toBeUndefined();
    expect(runTogether('SELECT * FROM t_', 'users')).toBeUndefined();
    expect(runTogether('user', 'name')).toBeUndefined();
  });

  it('formats a message that shows the text', () => {
    expect(queryProblemMessage({ kind: 'count', columns: 3, values: 2 })).toBe(
      'The INSERT lists 3 columns but 2 values. Give each column one value or bind placeholder.',
    );
    expect(queryProblemMessage({ kind: 'operand', snippet: 'a =' })).toBe(
      'The query text `...a =...` has a comparison operator with no operand after it, ' +
        'so the statement fails on the path that uses this fragment. Add a bind placeholder or the value.',
    );
    expect(queryProblemMessage({ kind: 'joined', snippet: 'tWHERE' })).toBe(
      'The query parts join into `...tWHERE...`, which runs two words together. ' +
        'Start each appended fragment with a space.',
    );
  });
});

describe('an insert with no values at all', () => {
  it('counts none for the empty list', () => {
    expect(queryTextProblem('INSERT INTO t (a) VALUES ()', { complete: true })).toEqual({
      kind: 'count',
      columns: 1,
      values: 0,
    });
  });
});
