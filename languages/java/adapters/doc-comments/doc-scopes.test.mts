import { describe, expect, it } from 'vitest';
import {
  bracePairs,
  closingAngle,
  isAsteriskBanner,
  nameAtEnd,
  nameIndex,
  withoutGenerics,
} from './doc-scopes.mts';

describe('isAsteriskBanner', () => {
  it.each([
    ['a line of asterisks', '*****', true],
    ['a short title between asterisks', '** Section **', true],
    ['a title with a sentence', '** This is a long title with many words **', false],
    ['plain prose on one line', ' Sums the orders. ', false],
    ['rows of asterisks over two lines', '\n *****\n *****\n ', true],
    ['a title framed by two rows of asterisks', '\n *****\n * Section\n *****\n ', true],
    ['a title framed with a sentence', '\n *****\n * Sums the orders.\n *****\n ', false],
    ['a title framed by one row only', '\n *****\n * Section\n * more prose\n ', false],
    ['a title with a closing row that is prose', '\n *****\n * Section\n * Notes\n ', false],
    ['a single prose line among blank lines', '\n * Sums the orders.\n *\n ', false],
    ['a single banner line among blank lines', '\n * ***** Section *****\n *\n ', true],
  ])('reads %s', (_name, body, expected) => {
    expect(isAsteriskBanner(body)).toBe(expected);
  });
});

describe('reading declaration text', () => {
  it('pairs braces by their parents and skips one that closes nothing', () => {
    expect(bracePairs('}{{}')).toEqual([
      { open: 1, close: 4, parent: -1 },
      { open: 2, close: 3, parent: 0 },
    ]);
  });

  it('matches an angle bracket across an arrow, or runs to the end', () => {
    expect([closingAngle('<() -> A>', 0), closingAngle('<A', 0)]).toEqual([8, 2]);
  });

  it('reads the name a header ends with, when it ends with one', () => {
    const headers = ['int `total` []', 'List<A>'];

    expect([headers.map(nameAtEnd), headers.map(nameIndex)]).toEqual([
      ['total', undefined],
      [4, 7],
    ]);
  });

  it('removes nested type arguments', () => {
    expect(withoutGenerics('Map<String, List<A>> byId')).toBe('Map  byId');
  });
});
