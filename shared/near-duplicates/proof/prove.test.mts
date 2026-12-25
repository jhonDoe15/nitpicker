import { describe, expect, it } from 'vitest';
import { javascriptUnits } from '../test-support/javascript.mts';
import { make, present } from '../tree/nodes.mts';
import type { TreeNode } from '../tree/tree-types.mts';
import { proveSameLogic, proveSameLogicWith, readable } from './prove.mts';
import type { Proof, ProofSide } from './prove.mts';
import type { AnswerFirst } from '../../logic/sync/ahead/decided-ahead.mts';

function sidesOf(source: string): [ProofSide, ProofSide] {
  const [left, right] = javascriptUnits(source).map((unit) => ({ unit, tree: unit.tree }));
  return [present(left), present(right)];
}

function proofOf(left: string, right: string): Proof | undefined {
  const source = `function left(a, b) {${left}}\nfunction right(a, b) {${right}}`;
  return proveSameLogic(sidesOf(source));
}

function guardOn(test: string): string {
  return `if (${test}) { return send(a, b, a.id, b.id, a.kind, 'x'); }
    return send(a, b, a.id, b.id, a.kind, 'y');`;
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

  it('keeps a name of the source that looks like a parameter number', () => {
    const [left, right] = sidesOf(`
      function left(a, b) { ${guardOn('$p7 * a > 1')} }
      function right(a, b) { ${guardOn('$p7 * a > 2')} }`);

    expect(proveSameLogic([left, right])).toEqual({
      proved: false,
      subject: 'outcome 1',
      counterexample: '(free:$p7 * a) = (/ 3.0 2.0)',
    });
  });
});

describe('the arithmetic and the counterexamples of a proof', () => {
  const guarded = (test: string) => `
    if (${test}) { return send(a, b, a.id, b.id, a.kind, 'y'); }
    return send(a, b, a.id, b.id, a.kind, 'x');`;

  it('shows NaN beside arithmetic on whole literals', () => {
    expect(proofOf(guarded('a > 1 + 2'), guarded('!(a <= 1 + 2)'))).toEqual({
      proved: false,
      subject: 'outcome 1',
      counterexample: 'a = NaN',
    });
  });

  it.each(['1.5 + 2', '-1.5', '0.1 + 0.2'])('shows NaN beside the constant %s', (constant) => {
    const right = guarded(`!(a <= ${constant})`);

    expect(proofOf(guarded(`a > ${constant}`), right)).toEqual({
      proved: false,
      subject: 'outcome 1',
      counterexample: 'a = NaN',
    });
  });

  it('reads arithmetic on literals as the number it makes', () => {
    expect(proofOf(guarded('a > 1.5 + 2'), guarded('a > 3.5'))).toEqual(PROVED);
  });

  it.each([
    ['"s"', '(a + "s") = 2.0, b = 2.0'],
    [String.raw`'s"\\'`, String.raw`(a + 's"\\') = 2.0, b = 2.0`],
  ])('shows the text %s as it is written', (text, counterexample) => {
    const [left, right] = [guarded(`a + ${text} === b`), guarded(`a + ${text} !== b`)];

    expect(proofOf(left, right)).toEqual({ proved: false, subject: 'outcome 1', counterexample });
  });

  it('gives no counterexample when the solver has none for a failed check', () => {
    const source = guarded('a > 10');
    const sides = sidesOf(`function left(a, b) {${source}}\nfunction right(a, b) {${source}}`);

    expect(proveSameLogicWith(() => [['outcome 1', 'false']])(sides)).toEqual({
      proved: false,
      subject: 'outcome 1',
      counterexample: undefined,
    });
  });

  it.each([
    ['name:"$p0" = 11.0', 'a = 11.0'],
    ['none', undefined],
  ])('takes the answer %s to why a check failed before Z3 is asked', (answer, counterexample) => {
    const sides = sidesOf(
      `function left(a, b) {${guarded('a > 10')}}\nfunction right(a, b) {${guarded('a > 20')}}`,
    );
    const explainsAll: AnswerFirst = (questions) =>
      questions.map(([id, { explain }]) => [id, explain ? answer : 'false']);

    expect(proveSameLogicWith(explainsAll)(sides)).toEqual({
      proved: false,
      subject: 'outcome 1',
      counterexample,
    });
  });
});

describe('a local that is only sometimes given a value', () => {
  it('proves nothing when it has no value to fall back on', () => {
    const body = (test: string) => `
      let kind;
      if (${test}) { kind = 'big'; }
      return send(a, b, a.id, b.id, a.kind, kind);`;

    expect(proofOf(body('a > 1'), body('1 < a'))).toBeUndefined();
  });
});

describe('a local that a condition may change', () => {
  it('proves two ways of writing the condition the same', () => {
    const body = (test: string) => `
      let kind = 1;
      if (${test}) { kind = 2; }
      return send(a, b, a.id, b.id, a.kind, kind);`;

    expect(proofOf(body('a > 1'), body('1 < a'))).toEqual(PROVED);
  });
});

describe('the text of a counterexample', () => {
  it.each([String.raw`"it\'s"`, String.raw`"it: \'s"`, String.raw`"\x41"`])(
    'keeps the literal %s of an identity test as it is written',
    (written) => {
      const [side] = sidesOf('function f(a, b) { return a; }\nfunction g(a, b) { return a; }');
      const atom = JSON.stringify(`#value #opaque is $p0 string:${written} + $p1`);

      expect(readable(`name:${atom} = NaN`, side)).toBe(
        `(#opaque is a string:${written} + b) = NaN`,
      );
    },
  );
});
