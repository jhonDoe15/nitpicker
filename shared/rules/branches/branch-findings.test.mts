import { describe, expect, it } from 'vitest';
import { identifier } from '../../near-duplicates/test-support/trees.mts';
import { NONE, make } from '../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../near-duplicates/tree/tree-types.mts';
import { branchKey } from './arm-keys.mts';
import { duplicateBranchFindings } from './duplicate-branches.mts';

const CONTEXT = { analyzerName: 'facts', isExcepted: () => false };

function at(node: TreeNode, start: number): TreeNode {
  return { ...node, start };
}

function bound(value: string): TreeNode {
  return identifier(value, 'bound');
}

function run(name: string): TreeNode {
  return make('evaluate', [make('call', [identifier(name)])]);
}

function body(...names: string[]): TreeNode {
  return make('block', names.map(run));
}

function condition(name: string, text: string | undefined, start: number): TreeNode {
  const test = make('name', [], { binding: 'bound', value: name, start });
  return text === undefined ? test : { ...test, text };
}

function chain(first: TreeNode, second: TreeNode, otherwise: TreeNode = NONE): TreeNode {
  const inner = at(make('if', [second, body('a', 'b'), otherwise]), 3);
  return at(make('if', [first, body('a', 'b'), make('block', [inner])]), 1);
}

function findings(file: string, ...statements: TreeNode[]): string[] {
  const tree = make('function', [NONE, make('parameters'), make('block', statements)]);
  return duplicateBranchFindings([{ file, name: 'pick', tree }], CONTEXT).map(
    ({ message }) => message.split(/\.? If this/u)[0] ?? '',
  );
}

describe('the local names a branch arm declares', () => {
  const named = (value: string) => make('declare', [NONE, bound(value), NONE]);
  const loop = (value: string) =>
    make('foreach', [
      NONE,
      bound(value),
      identifier('list'),
      make('block', [make('evaluate', [bound(value)])]),
    ]);
  const wrapped = (value: string) =>
    make('block', [make('evaluate', [named(value)]), make('evaluate', [bound(value)])]);

  it('spells a loop variable as a local', () => {
    expect(branchKey(loop('a'))).toBe(branchKey(loop('b')));
  });

  it('looks past a node that is no scope for the block of a declaration', () => {
    expect(branchKey(wrapped('a'))).toBe(branchKey(wrapped('b')));
  });
});

describe('arms left to the other tool of a language', () => {
  const tests = chain(condition('p', 'p', 1), condition('q', 'q', 3));
  const withElse = make('if', [condition('p', 'p', 1), body('a', 'b'), at(body('a', 'b'), 4)]);

  it('leaves adjacent Python arms with conditions to it', () => {
    expect(findings('app/a.py', tests)).toEqual([]);
  });

  it('reports a Python `else` that repeats an arm', () => {
    expect(findings('app/a.py', at(withElse, 1))).toEqual([
      'The arms for `p` (line 1) and `else` (line 4) have the same body. Merge them into one arm, or change the arm that was meant to differ',
    ]);
  });

  it('reports the same arms in another language', () => {
    expect(findings('src/a.ts', tests)).toEqual([
      'The arms for `p` (line 1) and `q` (line 3) have the same body. Merge them into one arm, or change the arm that was meant to differ',
    ]);
  });

  it('names a condition that has no source text', () => {
    const silent = chain(condition('p', undefined, 1), condition('q', undefined, 3));

    expect(findings('src/a.ts', silent)).toEqual([
      'The arms for `its condition` (line 1) and `its condition` (line 3) have the same body. Merge them into one arm, or change the arm that was meant to differ',
    ]);
  });
});

describe('arms that share their first or last statements', () => {
  const choice = (first: TreeNode, second: TreeNode) =>
    at(make('if', [condition('p', 'p', 1), first, second]), 1);

  it('counts the statements every arm starts with', () => {
    const shared = choice(body('a', 'b', 'c'), body('a', 'b', 'd', 'e'));

    expect(findings('src/a.ts', make('block', [shared]))).toEqual([
      'Every arm of the `if` on line 1 starts with the same 2 statements. Move them before the `if`',
    ]);
  });

  it('counts a whole arm that another one repeats and extends', () => {
    const shared = choice(body('a', 'b'), body('a', 'b', 'c'));

    expect(findings('src/a.ts', make('block', [shared]))).toEqual([
      'Every arm of the `if` on line 1 starts with the same 2 statements. Move them before the `if`',
    ]);
  });

  it('names one shared statement in the singular', () => {
    const shared = choice(body('b', 'a'), body('c', 'a'));

    expect(findings('src/a.ts', make('block', [shared]))).toEqual([
      'Every arm of the `if` on line 1 ends with the same statement. Move it after the `if`',
    ]);
  });

  it('names a `when` without a subject', () => {
    const arm = (test: string, ...names: string[]) =>
      make('statement', [condition(test, test, 2), body(...names)], { value: 'case' });
    const other = make('statement', [body('x', 'c')], { value: 'else' });
    const when = at(make('statement', [NONE, arm('p', 'x', 'a'), other], { value: 'when' }), 1);

    expect(findings('src/a.kt', make('block', [when]))).toEqual([
      'Every arm of the `when` on line 1 starts with the same statement. Move it before the `when`',
    ]);
  });
});

describe('an `else` that repeats the inner `else`', () => {
  const test = (name: string) => condition(name, name, 1);
  const shared = () => body('a', 'b');

  it('negates the inner condition in Python when the arm repeated is the inner `then`', () => {
    const inner = at(make('if', [test('q'), shared(), body('c', 'd')]), 2);
    const outer = at(make('if', [test('p'), make('block', [inner]), at(shared(), 5)]), 1);

    expect(findings('app/a.py', outer)).toEqual([
      'The `else` on line 5 repeats the inner `else` of the `if` on line 2. Use one test, `if p and not q:`, for the inner branch, and keep a single `else`',
    ]);
  });
});
