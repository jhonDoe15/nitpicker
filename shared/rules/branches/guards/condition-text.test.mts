import { describe, expect, it } from 'vitest';
import { identifier, memberOf, callOf } from '../../../near-duplicates/test-support/trees.mts';
import { make } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';
import { ifHead, joined, negated } from './condition-text.mts';
import { hasNoSideEffects } from './side-effects.mts';

function written(kind: string, value: string, text?: string, children: TreeNode[] = []): TreeNode {
  return make(kind, children, text === undefined ? { value } : { value, text });
}

describe('two conditions written as one', () => {
  const name = written('name', 'a', 'a');

  it.each([
    ['a plain name', name, 'a && a'],
    ['a negation', written('unary', '!', '!a'), '!a && !a'],
    ['another unary', written('unary', '-', '-a'), '(-a) && (-a)'],
    ['the same operator', written('binary', '&&', 'b && c'), 'b && c && b && c'],
    ['a looser operator', written('binary', '||', 'b || c'), '(b || c) && (b || c)'],
    ['a comparison', written('binary', '<', 'b < c'), 'b < c && b < c'],
    ['a fallback', written('binary', '??', 'b ?? c'), '(b ?? c) && (b ?? c)'],
    ['a conditional', written('conditional', '?', 'b ? c : d'), '(b ? c : d) && (b ? c : d)'],
    ['a node with no text', written('name', 'a'), ' && '],
    ['a comparison with no text', written('binary', '||', undefined), '() && ()'],
  ])('groups %s only when it has to', (_name, node, expected) => {
    expect(joined([node, node], 'and', 'a.ts')).toBe(expected);
  });

  it('uses words in Python', () => {
    expect(joined([name, name], 'or', 'a.py')).toBe('a or a');
  });

  it.each([
    ['a negation', make('unary', [name], { value: '!', text: '!a' }), 'a.ts', 'a'],
    ['a negation of unwritten code', written('unary', '!', '!a'), 'a.ts', '!(!a)'],
    ['another unary', written('unary', '-', '-a'), 'a.ts', '!(-a)'],
    ['a name', name, 'a.py', 'not a'],
    ['a name with no text', written('name', 'a'), 'a.ts', '!'],
    ['a comparison with no text', written('binary', '<', undefined), 'a.ts', '!()'],
  ])('negates %s', (_name, node, file, expected) => {
    expect(negated(node, file)).toBe(expected);
  });

  it.each([
    ['a.py', 'if a:'],
    ['a.go', 'if a'],
    ['a.ts', 'if (a)'],
  ])('writes the head of an if in %s', (file, expected) => {
    expect(ifHead('a', file)).toBe(expected);
  });
});

describe('a condition that only reads', () => {
  const user = identifier('user');
  const byValue = make('name', [], { value: 'len' });

  it.each([
    ['a reading function', callOf(identifier('len'), user), true],
    ['a reading function with no text', callOf(byValue, user), true],
    ['a nameless function', callOf(make('name'), user), false],
    ['another function', callOf(identifier('save'), user), false],
    ['a getter', callOf(memberOf(user, 'getName')), true],
    ['a listed accessor', callOf(memberOf(user, 'size')), true],
    ['a getter given an argument', callOf(memberOf(user, 'getName'), user), false],
    ['another method', callOf(memberOf(user, 'save')), false],
    ['a method with no name', callOf(make('member', [user])), false],
    ['a call of a call', callOf(callOf(identifier('make'))), false],
    ['a negation', make('unary', [user], { value: 'not' }), true],
    ['an increment', make('unary', [user], { value: '++' }), false],
    ['an assignment', make('assign', [user, user], { value: '=' }), false],
  ])('judges %s', (_name, condition, reads) => {
    expect(hasNoSideEffects(condition)).toBe(reads);
  });
});
