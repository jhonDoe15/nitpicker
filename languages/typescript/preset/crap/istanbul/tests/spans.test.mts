import { describe, expect, it } from 'vitest';
import { MAX_COLUMN, parseLineSpan, parsePosition, parseSpan } from '../spans.mts';

describe('coverage positions', () => {
  it.each([
    [
      { line: 2, column: 3 },
      { line: 2, column: 3 },
    ],
    [{ line: 2 }, { line: 2, column: MAX_COLUMN }],
    ['2:3', undefined],
    [{ line: 0, column: 3 }, undefined],
    [{ line: 1.5, column: 3 }, undefined],
    [{ line: '2', column: 3 }, undefined],
    [{ line: 2, column: -1 }, undefined],
    [{ line: 2, column: 'x' }, undefined],
  ])('reads the position %j', (value, position) => {
    expect(parsePosition(value)).toEqual(position);
  });

  it.each([
    ['1:0-2:0', undefined],
    [{ start: { line: 3, column: 0 }, end: { line: 2, column: 0 } }, undefined],
    [{ start: { line: 1, column: 0 } }, undefined],
    [
      { start: { line: 1, column: 0 }, end: { line: 2, column: 4 } },
      { startLine: 1, startColumn: 0, endLine: 2, endColumn: 4 },
    ],
  ])('reads the span %j', (value, span) => {
    expect(parseSpan(value)).toEqual(span);
  });

  it.each([
    [4, { startLine: 4, startColumn: 0, endLine: 4, endColumn: MAX_COLUMN }],
    [0, undefined],
    [undefined, undefined],
  ])('spans the whole line %j', (line, span) => {
    expect(parseLineSpan(line)).toEqual(span);
  });
});
