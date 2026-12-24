import { beforeAll, describe, expect, it } from 'vitest';
import { ownNodes, runAnalysis } from '../../extract/partial/flow.mts';
import { present } from '../../tree/nodes.mts';
import { javaTree, methodsIn, statementsIn, type JavaTree } from './test-support/java-tree.mts';

const trees: JavaTree[] = [];

beforeAll(async () => {
  trees.push(await javaTree());
});

function analysed(body: string, run = 1): unknown {
  const method = present(methodsIn(present(trees[0])(`class A { int f(int p) { ${body} } }`))[0]);
  return runAnalysis(method, statementsIn(method).slice(0, run));
}

const EARLY = 'the run returns early on some paths';
const THROWS = 'the run may end by throwing, so the method could lack a return after the call';
const JUMPS = 'the run jumps out of itself';
const UNNAMEABLE =
  'the value that the code after the run uses has a type the shared method cannot name';

function value(name: string, type: string, prefix = ''): object {
  return { output: { kind: 'value', where: '0:0', name, type, prefix } };
}

const NOTHING = { output: { kind: 'none' } };

describe('the control flow of a Java run', () => {
  it.each([
    ['a final return with a value', 'return p;', { output: { kind: 'return' } }],
    ['a return without a value', 'return;', { problem: EARLY }],
    ['a return inside a branch', 'if (p > 0) { return 1; }', { problem: EARLY }],
    ['a loop with a break', 'for (int i = 0; i < p; i++) { break; }', NOTHING],
    ['a loop with a continue', 'while (p > 0) { continue; }', NOTHING],
    ['a switch with a break', 'switch (p) { case 1: break; }', NOTHING],
    ['a continue inside a switch alone', 'switch (p) { case 1: continue; }', { problem: JUMPS }],
    ['a labelled break', 'for (;p > 0;) { break out; }', { problem: JUMPS }],
    ['a break without a loop', 'if (p > 0) { break; }', { problem: JUMPS }],
    [
      'a yield',
      'int v = switch (p) { default -> { yield 1; } };',
      { problem: 'the run yields or has a label' },
    ],
    ['a label', 'if (p > 0) { here: g(); }', { problem: 'the run yields or has a label' }],
    ['a write to a parameter', 'p++;', { problem: 'the run writes a variable declared before it' }],
    ['a throw', 'throw new E();', { problem: THROWS }],
    ['an if with an else', 'if (p > 0) { g(); } else { h(); }', { problem: THROWS }],
    ['an endless while', 'while (true) { g(); }', { problem: THROWS }],
    ['an endless for', 'for (;;) { g(); }', { problem: THROWS }],
    ['a block that throws', '{ throw new E(); }', { problem: THROWS }],
    ['a try that throws', 'try { throw new E(); } finally { g(); }', { problem: THROWS }],
    ['a resource block that throws', 'try (R r = o()) { throw new E(); }', { problem: THROWS }],
    ['a switch that throws', 'switch (p) { default -> throw new E(); }', { problem: THROWS }],
    ['a block that does not throw', '{ g(); }', NOTHING],
    [
      'a statement of another kind',
      'synchronized (this) { g(); }',
      { problem: 'the run has a statement of a kind the shared method cannot take' },
    ],
    ['a local class', 'if (p > 0) { class B {} }', { problem: 'the run declares a local class' }],
    ['a return inside a lambda', 'Runnable r = () -> { return; };', NOTHING],
  ])('analyses %s', (_name, body, expected) => {
    expect(analysed(body)).toEqual(expected);
  });

  it.each([
    ['a plain value', 'int v = p; g(v);', value('v', 'int')],
    ['a final value', 'final int v = p; g(v);', value('v', 'int', 'final ')],
    ['a value declared with var', 'var v = p; g(v);', { problem: UNNAMEABLE }],
    ['an annotated value', '@N int v = p; g(v);', { problem: UNNAMEABLE }],
    ['a value with trailing dimensions', 'int v[] = q(); g(v);', { problem: UNNAMEABLE }],
  ])('names the output of %s', (_name, body, expected) => {
    expect(analysed(body)).toEqual(expected);
  });

  it('refuses a run that returns and defines a value used later', () => {
    expect(analysed('int v = p; return v; g(v);', 2)).toEqual({
      problem: 'the run returns a value and also defines one that the code after it uses',
    });
  });

  it('keeps the statements of a lambda out of the nodes of the run', () => {
    const method = present(
      methodsIn(present(trees[0])('class A { void f() { g(() -> h()); } }'))[0],
    );
    const names = ownNodes(statementsIn(method))
      .filter(({ type }) => type === 'identifier')
      .map(({ text }) => text);
    expect(names).toEqual(['g']);
  });
});
