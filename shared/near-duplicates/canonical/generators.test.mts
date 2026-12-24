import { describe, expect, it } from 'vitest';
import { NONE, make } from '../tree/nodes.mts';
import type { TreeNode } from '../tree/tree-types.mts';
import { callOf, identifier, outline } from '../test-support/trees.mts';
import { libraryMatch } from './library.mts';
import { leavesRun } from './effects.mts';
import { rewriteStatements } from './statements.mts';

const ITEMS = identifier('items');
const OK = identifier('ok');
const KEPT = identifier('kept');
const X = identifier('x', 'bound');

function loopOf(...filters: TreeNode[]): TreeNode {
  return make('statement', [X, ITEMS, ...filters], { value: 'comprehension' });
}

function generator(value: string, ...loops: TreeNode[]): TreeNode {
  return make('expression', [OK, ...loops], { value });
}

function anyText(body: string): string {
  return `expression:any(name:items,lambda(parameters(parameter(none,name:x)),block(return(${body}))))`;
}

describe('a builtin match over a generator', () => {
  it.each([
    ['any', 'generator', [], anyText('name:ok')],
    ['all', 'list-comprehension', [], `unary:!(${anyText('unary:!(name:ok)')})`],
    ['none', 'generator', [], `unary:!(${anyText('name:ok')})`],
    ['any', 'generator', [KEPT], anyText('binary:&&(name:kept,name:ok)')],
    ['all', 'generator', [KEPT], `unary:!(${anyText('binary:&&(name:kept,unary:!(name:ok))')})`],
  ])('reads %s over a %s as a test of its items', (builtin, kind, filters, expected) => {
    const call = callOf(identifier(builtin), generator(kind, loopOf(...filters)));

    expect(outline(libraryMatch(call))).toBe(expected);
  });

  it.each([
    ['a plain collection', ITEMS],
    ['another kind of expression', generator('array', loopOf())],
    ['a generator over two collections', generator('generator', loopOf(), loopOf())],
  ])('leaves %s alone', (_name, argument) => {
    expect(libraryMatch(callOf(identifier('any'), argument))).toBeUndefined();
  });
});

describe('leaving a run of statements', () => {
  const labelled = make('continue', [], { value: 'outer' });
  const loop = (statement: TreeNode) => make('while', [OK, make('block', [statement])]);
  const choice = (statement: TreeNode) => make('statement', [OK, statement], { value: 'switch' });

  it.each([
    ['a labelled continue inside a loop', loop(labelled), true],
    ['a plain continue inside a loop', loop(make('continue')), false],
    ['a plain break inside a switch', choice(make('break')), false],
    ['a plain continue inside a switch', choice(make('continue')), true],
  ])('reads %s', (_name, statement, leaves) => {
    expect(leavesRun([statement])).toBe(leaves);
  });
});

describe('statement forms', () => {
  const work = make('evaluate', [OK]);
  const empty = make('block');

  it('reads a for loop without a condition as a loop that always runs', () => {
    const endless = make('for', [empty, NONE, empty, make('block', [work])]);

    expect(rewriteStatements([endless]).map(outline)).toEqual([
      'while(literal:true,block(evaluate(name:ok)))',
    ]);
  });

  it('drops an empty else', () => {
    const guarded = make('if', [OK, make('block', [work, work]), empty]);

    expect(rewriteStatements([guarded]).map(outline)).toEqual([
      'if(name:ok,block(evaluate(name:ok),evaluate(name:ok)),none)',
    ]);
  });

  it('opens a block written among the statements', () => {
    const nested = make('block', [work, work]);

    expect(rewriteStatements([nested])).toEqual([work, work]);
  });
});
