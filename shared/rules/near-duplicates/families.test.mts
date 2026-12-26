import { describe, expect, it } from 'vitest';
import { identifier } from '../../near-duplicates/test-support/trees.mts';
import { make } from '../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../near-duplicates/tree/tree-types.mts';
import type { NearFinding, NearHole, NearPair, NearSide } from './near-types.mts';
import { isObjectContractBoilerplate } from './object-contract.mts';
import { isTypeSpecialized } from './type-families.mts';

function sideOf(side: number, file: string, name: string, tree: TreeNode = make('function')) {
  return { side, file, name, start: 1, end: 2, tokens: 10, final: true, tree } satisfies NearSide;
}

function finding(
  parameters: Pick<NearHole, 'a' | 'b'>[],
  verdict = 'parameterizable',
): NearFinding {
  return {
    verdict,
    units: [],
    template: make('function'),
    parameters: parameters.map((hole) => ({ ...hole, passable: true })),
    rewritten: false,
  };
}

function type(value?: string): TreeNode {
  return make('type', [], value === undefined ? {} : { value });
}

describe('the boilerplate of an object contract', () => {
  const withLoop = make('function', [make('while')]);
  const pair: NearPair = [
    sideOf(1, 'Order.java', 'app.Order.equals(Object)', withLoop),
    sideOf(0, 'Item.java', 'app.Item.equals(Object)', withLoop),
  ];
  const text = (value: string) => make('literal', [], { literal: 'string', value });
  const member = (value: string) => make('name', [], { value });
  const spelled = (value: string) => make('type', [], { text: value });

  it.each([
    ['members of each class', [{ a: member('app.Item#id'), b: member('app$Order#key') }], true],
    ['the classes themselves', [{ a: spelled('app.Item'), b: type('Order') }], true],
    ['their names inside a text', [{ a: text('Item()'), b: text('Order()') }], true],
    [
      'a member of each and the text that names it',
      [
        { a: member('Item#id'), b: member('Order#key') },
        { a: text('id=Item'), b: text('key=Order') },
      ],
      true,
    ],
    ['nothing', [], true],
    ['a member of another class', [{ a: member('Other#id'), b: member('Order#key') }], false],
    ['a name that is no member', [{ a: member('id'), b: member('key') }], false],
    ['types with no name', [{ a: type(), b: type() }], false],
    ['different texts', [{ a: text('first'), b: text('second') }], false],
    [
      'a text with no value',
      [{ a: text('x'), b: make('literal', [], { literal: 'string' }) }],
      false,
    ],
  ])('covers a pair that differs in %s', (_name, holes, expected) => {
    expect(isObjectContractBoilerplate(finding(holes), pair)).toBe(expected);
  });
});

describe('functions specialized by type', () => {
  const unit = (side: number, tree?: TreeNode) => sideOf(side, 'Sums.java', 'sum', tree);
  const pair: NearPair = [unit(0), unit(1)];
  const number = make('literal', [], { literal: 'number', value: '4' });
  const cast = make('expression', [type('int'), number], { value: 'cast' });
  const width = { a: type('int'), b: type('long') };
  const spelled = (value: string) => make('name', [], { text: value });

  it.each([
    ['types and sizes', [width, { a: number, b: cast }], true],
    ['type words in plural', [{ a: identifier('ints'), b: identifier('longs') }], true],
    ['a generic type', [{ a: type('T'), b: type('int') }], true],
    ['references spelled alike', [{ a: spelled('parseInt'), b: spelled('parseInt') }], false],
    [
      'types spelled only in text',
      [{ a: make('type', [], { text: 'int' }), b: type('long') }],
      true,
    ],
    ['nodes with no words', [{ a: type(), b: type() }], false],
    ['a size alone', [{ a: number, b: number }], false],
    ['a whole expression', [{ a: make('call', [identifier('f')]), b: type('int') }], false],
    ['nothing', [], false],
  ])('reads a pair that differs in %s', (_name, holes, expected) => {
    expect(isTypeSpecialized(finding(holes), pair)).toBe(expected);
  });

  function signature(returned: string, ...parameters: (TreeNode | undefined)[]): TreeNode {
    const list = parameters.map((each) => make('parameter', each === undefined ? [] : [each]));
    return make('function', [type(returned), make('parameters', list)]);
  }

  it.each([
    ['differ by type', signature('int', type('int')), signature('long', type('long')), true],
    ['are the same', signature('int'), signature('int'), false],
    ['differ in length', signature('int', type('int')), signature('long'), false],
    ['lack a return', make('function'), signature('int'), false],
    ['lack a type', signature('int', undefined), signature('long', type('long')), false],
  ])('compares a shared run in signatures that %s', (_name, left, right, expected) => {
    const run = finding([], 'partial-run');

    expect(isTypeSpecialized(run, [unit(0, left), unit(1, right)])).toBe(expected);
  });
});
