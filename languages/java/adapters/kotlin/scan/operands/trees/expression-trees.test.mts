import { describe, expect, it } from 'vitest';
import { scanKotlinSource } from '../../typed/typed-scan.mts';
import type { Forest, Tree } from '../../typed/operand-shapes.mts';
import { expressionForest } from '../operand-terms.mts';

function shape(forest: Forest, node: Tree): string {
  if (node.operator !== undefined) {
    return `[${shape(forest, node.left)} ${node.operator} ${shape(forest, node.right)}]`;
  }
  const tokens = forest.tokens.slice(node.first, node.last + 1);
  return tokens.map(({ text }) => text).join(' ');
}

function trees(source: string): string[] {
  const forest = expressionForest(scanKotlinSource(source));
  return forest.roots.map((root) => shape(forest, root));
}

describe('the trees of Kotlin expressions', () => {
  it.each([
    ['precedence and order', 'a + b * c - d', ['[[a + [b * c]] - d]']],
    ['prefix and postfix operators', '-a + !b!! + c++', ['[[- a + ! b !!] + c ++]']],
    ['a member chain and a labelled this', 'x?.y.z == this@Outer', ['[x ?. y . z == this @Outer]']],
    [
      'calls, a trailing lambda and an index',
      'f(a) { it } ?: g[0]',
      ['[f ( a ) { it } ?: g [ 0 ]]', 'a', 'it', '0'],
    ],
    ['a generic call', 'a<Int>(1) + b', ['[a < Int > ( 1 ) + b]', '1']],
    ['a chain of angle brackets that opens no generic', 'a < b > c', ['[[a < b] > c]']],
    ['an angle bracket nothing closes', 'a<b', ['[a < b]']],
    ['a generic type before a comparison', 'x as List<Int> > 0', ['[[x as List < Int >] > 0]']],
    ['nested generic types', 'x as A<B<C>> ?: y', ['[[x as A < B < C > >] ?: y]']],
    ['a comparison after a cast', 'a as B < c', ['[[a as B] < c]']],
    ['infix calls', 'a shl 2 and b', ['[[a shl 2] and b]']],
    ['a group on the next line, which calls nothing', '(a\n(b))', ['( a ( b ) )', 'b']],
    ['a not-null assertion on the next line', '(a\n!!)', ['( a !! )', 'a !!']],
    [
      'the conditions of when branches',
      'when (x) { in 1..2 -> a\n is B -> b\n is -> c }',
      ['( x )', '{ in 1 .. 2 -> a is B -> b is -> c }', 'x', '[1 .. 2]', 'a', 'B', 'b', 'c'],
    ],
  ])('reads %s', (_name, source, expected) => {
    expect(trees(source)).toEqual(expected);
  });

  it.each(['x is )', 'x as', 'a.', 'a.1 + 2', 'x && !', 'a +', 'a + =', 'a b', ')', '('])(
    'builds no tree for the unfinished source %j',
    (source) => {
      expect(trees(source)).toEqual([]);
    },
  );

  it('keeps no target for a compound assignment that has none', () => {
    expect(expressionForest(scanKotlinSource('(+= 1)')).compounds).toEqual([]);
  });
});
