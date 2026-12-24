import { describe, expect, it } from 'vitest';
import { javascriptUnits } from '../test-support/javascript.mts';
import { make, present } from '../tree/nodes.mts';
import type { TreeNode } from '../tree/tree-types.mts';
import { proveSameLogic } from './prove.mts';
import type { Proof, ProofSide } from './prove.mts';

function sidesOf(source: string): [ProofSide, ProofSide] {
  const [left, right] = javascriptUnits(source).map((unit) => ({ unit, tree: unit.tree }));
  return [present(left), present(right)];
}

function proofOf(left: string, right: string): Proof | undefined {
  const source = `function left(a, b) {${left}}\nfunction right(a, b) {${right}}`;
  return proveSameLogic(sidesOf(source));
}

const PROVED = { proved: true };

describe('proveSameLogic', () => {
  it('joins the conditions of two guards that return the same thing', () => {
    const split = `
      if (a > 10) { return send(a, b, a.id, b.id, a.kind, 'big'); }
      if (b > 10) { return send(a, b, a.id, b.id, a.kind, 'big'); }
      return send(a, b, a.id, b.id, a.kind, 'small');`;
    const swapped = `
      if (b > 10) { return send(a, b, a.id, b.id, a.kind, 'big'); }
      if (a > 10) { return send(a, b, a.id, b.id, a.kind, 'big'); }
      return send(a, b, a.id, b.id, a.kind, 'small');`;

    expect(proofOf(split, swapped)).toEqual(PROVED);
  });

  it('shows NaN when only NaN tells two conditions apart', () => {
    const body = (test: string) => `
      if (${test}) { return send(a, b, a.id, b.id, a.kind, 'y'); }
      return send(a, b, a.id, b.id, a.kind, 'x');`;

    expect(proofOf(body('a > 1'), body('!(a <= 1)'))).toEqual({
      proved: false,
      subject: 'outcome 1',
      counterexample: 'a = NaN',
    });
  });

  it('does not call a truthy value NaN', () => {
    const body = (test: string) => `
      if (${test}) { return send(a, b, a.id, b.id, a.kind, 'y'); }
      return send(a, b, a.id, b.id, a.kind, 'x');`;
    const found = proofOf(body('a'), body('a && a > 1'));

    expect(found?.proved === false && found.counterexample?.includes('NaN')).toBe(false);
  });

  it('proves a local that holds the same value on both sides, NaN included', () => {
    const body = `
      const limit = a;
      if (limit > 1) { return send(a, b, a.id, b.id, a.kind, 'y'); }
      return send(a, b, a.id, b.id, a.kind, 'x');`;

    expect(proofOf(body, body)).toEqual(PROVED);
  });

  it('compares negated numbers as whole numbers', () => {
    const body = (test: string) => `
      if (${test}) { return send(a, b, a.id, b.id, a.kind, 'low'); }
      return send(a, b, a.id, b.id, a.kind, 'high');`;

    expect(proofOf(body('-a > 1'), body('1 < -a'))).toEqual(PROVED);
  });

  it('proves locals that hold the same truth value', () => {
    const body = (test: string) => `
      const open = ${test};
      if (open) { return send(a, b, a.id, b.id, a.kind, 'open'); }
      return send(a, b, a.id, b.id, a.kind, 'closed');`;

    expect(proofOf(body('a > 1'), body('1 < a'))).toEqual(PROVED);
  });

  it('proves locals that hold the same value', () => {
    const body = (value: string) => `
      const limit = ${value};
      if (limit > 1) { return send(a, b, a.id, b.id, a.kind, 'over'); }
      return send(a, b, a.id, b.id, a.kind, 'under');`;

    expect(proofOf(body('5'), body('5'))).toEqual(PROVED);
  });

  const guarded = (extra: string, value: string) => `
    ${extra}
    if (a > 1) { return send(a, b, a.id, b.id, a.kind, ${value}); }
    return send(a, b, a.id, b.id, a.kind, 'none');`;

  it.each([
    ['return different things', guarded('', "'one'"), guarded('', "'two'")],
    ['keep a different number of locals', guarded('let t = a;', 'b'), guarded('', 'b')],
    ['declare a local with no value', guarded('let t;', 'b'), guarded('let t;', 'b')],
    ['return a local from a guard', guarded('const t = b;', 't'), guarded('const t = b;', 't')],
  ])('proves nothing when the two sides %s', (_name, left, right) => {
    expect(proofOf(left, right)).toBeUndefined();
  });

  it('names a parameter by its value when it has no spelling', () => {
    const [left, right] = sidesOf(`
      function left(a, b) {
        if (a > 1) { return send(a, b, a.id, b.id, a.kind, 'x'); }
        return send(a, b, a.id, b.id, a.kind, 'y');
      }
      function right(a, b) {
        if (a > 2) { return send(a, b, a.id, b.id, a.kind, 'x'); }
        return send(a, b, a.id, b.id, a.kind, 'y');
      }`);
    const unspelled = (tree: TreeNode): TreeNode => {
      const [returned, parameters, body] = tree.children.map((child) => present(child));
      const bare = present(parameters).children.map(({ children: [type, name] }) => {
        const { kind, value } = present(name);
        return make('parameter', [present(type), make(kind, [], { binding: 'bound', value })]);
      });
      return make(tree.kind, [present(returned), make('parameters', bare), present(body)]);
    };

    const bare: ProofSide = { unit: left.unit, tree: unspelled(left.tree) };

    expect(proveSameLogic([bare, right])).toEqual(proveSameLogic([left, right]));
  });
});
