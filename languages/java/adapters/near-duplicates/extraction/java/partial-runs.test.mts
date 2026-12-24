import { beforeAll, describe, expect, it } from 'vitest';
import { inputsOf, thrownTypes } from '../../extract/partial/inputs.mts';
import { insideCatchingTry, runStatements } from '../../extract/partial/runs.mts';
import { present } from '../../tree/nodes.mts';
import { javaTree, methodsIn, statementsIn, type JavaTree } from './test-support/java-tree.mts';

const trees: JavaTree[] = [];

beforeAll(async () => {
  trees.push(await javaTree());
});

function methods(text: string) {
  return methodsIn(present(trees[0])(`class A { ${text} }`));
}

function inputs(first: string, second: string, bindings: [string, string][]): unknown {
  const sides = methods(`void a(int p) { ${first} } void b(int p) { ${second} }`).map((method) => ({
    method,
    statements: statementsIn(method).slice(-1),
  }));
  return inputsOf(sides, bindings);
}

const UNTYPED = 'an input of the run has no declared type, or a different one in each copy';

const CALL = 'g();';
const INT = 'int';

describe('the inputs of a Java run', () => {
  it('orders the outer values by their first use and keeps their types', () => {
    const body = 'int n = 0; for (String s : list) { g(p, n, s); }';
    expect(
      inputs(body, body, [
        ['n', 'n'],
        ['p', 'p'],
      ]),
    ).toEqual({
      inputs: [
        { names: ['p', 'p'], type: INT },
        { names: ['n', 'n'], type: INT },
      ],
    });
  });

  it.each([
    ['declared with var', 'var n = 0; g(n);'],
    ['declared without a value', 'int n; g(n);'],
    ['never declared', 'g(n);'],
    ['declared twice with two types', '{ int n = 0; } long n = 0; g(n);'],
  ])('refuses an input %s', (_name, body) => {
    expect(inputs(body, body, [['n', 'n']])).toEqual({ problem: UNTYPED });
  });

  it('refuses an input whose type differs between the copies', () => {
    expect(inputs('int n = 0; g(n);', 'long n = 0; g(n);', [['n', 'n']])).toEqual({
      problem: UNTYPED,
    });
  });

  it('keeps an unused binding last and leaves the locals of the run out', () => {
    const body = 'int m = 0; int n = 0; { int k = n; }';
    expect(
      inputs(body, body, [
        ['m', 'm'],
        ['n', 'n'],
        ['k', 'k'],
      ]),
    ).toEqual({
      inputs: [
        { names: ['n', 'n'], type: INT },
        { names: ['m', 'm'], type: INT },
      ],
    });
  });

  it('refuses a name that is a local of the run in one copy only', () => {
    expect(inputs('int n = 0;', 'int m = 0;', [['n', 'p']])).toEqual({
      problem: 'one copy names a local of the run where the other names an outer one',
    });
  });

  it('lists the types a run throws, leaving rethrown values unnamed', () => {
    const [method] = methods('void a(E e) { throw new E(); throw e; }');
    expect(thrownTypes(statementsIn(present(method)))).toBe('E,');
  });
});

describe('the statements of a Java run', () => {
  it('finds the window of a block by its lines and only there', () => {
    const [method] = methods('void a() {\n g();\n h();\n }');
    const texts = (start: number, end: number) =>
      runStatements(present(method), { start, end })?.map(({ text }) => text);
    expect([texts(2, 3), texts(4, 5)]).toEqual([[CALL, 'h();'], undefined]);
  });

  it.each([
    ['the body of a try with a catch', 'try { g(); } catch (E e) {}', true],
    ['the body of a try without a catch', 'try { g(); } finally {}', false],
    ['a catch clause', 'try {} catch (E e) { g(); }', false],
    ['no try', 'if (x) { g(); }', false],
  ])('tells whether a run in %s is caught', (_name, body, caught) => {
    const [method] = methods(`void a() {\n ${body.replace(CALL, '\n g();\n ')}\n }`);
    const line =
      present(method)
        .text.split('\n')
        .findIndex((row) => row.trim() === CALL) + 1;
    const statements = present(runStatements(present(method), { start: line, end: line }));
    expect(insideCatchingTry(statements)).toBe(caught);
  });
});
