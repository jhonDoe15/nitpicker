import { beforeAll, describe, expect, it } from 'vitest';
import type { AlignState, Candidate } from '../../extract-types.mts';
import {
  childrenStep,
  descendants,
  holesOf,
  isWritten,
  javaTypeOf,
  pairOf,
  roleOf,
  runsOf,
} from '../../extract/syntax.mts';
import { present } from '../../tree/nodes.mts';
import { inSourceOrder, javaTree, methodsIn, type JavaTree } from './test-support/java-tree.mts';

const trees: JavaTree[] = [];

beforeAll(async () => {
  trees.push(await javaTree());
});

function parsed(text: string) {
  return present(trees[0])(text);
}

function emptyState(): AlignState {
  return {
    forward: new Map(),
    backward: new Map(),
    holes: new Map(),
    typeSites: new Set(),
    pending: [],
  };
}

function stepped(first: string, second: string): unknown[] {
  const text = `class A { void a() { ${first} } void a() { ${second} } }`;
  const bodies = pairOf(methodsIn(parsed(text)).map((method) => method.childForFieldName('body')));
  const state = emptyState();
  return [childrenStep(bodies, state), state.pending.length];
}

const CALL = 'g(1);';
describe('the Java syntax queries of near-duplicate extraction', () => {
  it('types each kind of literal', () => {
    const root = parsed(
      'class A { Object[] o = { 1, 2L, 0x1, 010, 0b1, 1.5, 1.5f, 0x1p1F, \'c\', "s", true, false, null }; }',
    );
    const types = inSourceOrder(descendants(root))
      .filter((node) => javaTypeOf(node) !== undefined)
      .map((node) => `${node.text} ${String(javaTypeOf(node))}`);
    expect(types).toEqual([
      '1 int',
      '2L long',
      '0x1 int',
      '010 int',
      '0b1 int',
      '1.5 double',
      '1.5f float',
      '0x1p1F float',
      "'c' char",
      '"s" String',
      'true boolean',
      'false boolean',
    ]);
  });

  it('tells how each identifier is used', () => {
    const root = parsed(
      'class A { void f(int p) { out: for (int i : p) { g.h(i); break out; } } }',
    );
    const roles = inSourceOrder(descendants(root))
      .filter(({ type }) => type === 'identifier')
      .map((node) => `${node.text}:${roleOf(node)}`);
    expect(roles).toEqual([
      'A:reference',
      'f:reference',
      'p:declaration',
      'out:other',
      'i:declaration',
      'p:reference',
      'g:reference',
      'h:member',
      'i:reference',
      'out:other',
    ]);
  });

  it('sees no write and a plain reference at the root', () => {
    const root = parsed('class A {}');
    expect([roleOf(root), isWritten(root)]).toEqual(['reference', false]);
  });

  it.each([
    ['the same statements', CALL, CALL, [undefined, 3]],
    ['another number of parts', CALL, '', ['the copies are shaped differently', 0]],
  ])('steps into %s', (_name, first, second, expected) => {
    expect(stepped(first, second)).toEqual(expected);
  });

  it('refuses two different tokens', () => {
    const [left, right] = pairOf(
      descendants(parsed('class A { int a = 1; int b = 2; }')).filter(
        ({ type }) => type === 'decimal_integer_literal',
      ),
    );
    expect(childrenStep([left, right], emptyState())).toBe('the copies differ in a token');
  });

  it('reads the runs and the differing values of a candidate', () => {
    const runs = [{ start: 1, end: 2 }, { start: 3 }, 'no'];
    const unit = { file: 'A.java', name: 'a', start: 1, end: 2, side: 'first' };
    const candidate: Candidate = {
      pair: [unit, unit],
      finding: { verdict: 'identical' },
      reported: { tool: 'structure', rule: 'near-duplicate', path: 'A.java', line: 1 },
      first: unit,
      second: unit,
    };
    expect([runsOf({ runs }), runsOf({}), holesOf(candidate)]).toEqual([
      [{ start: 1, end: 2 }],
      [],
      0,
    ]);
  });
});
