import { describe, expect, it } from 'vitest';
import { javascriptUnits } from '../test-support/javascript.mts';
import type { JavascriptUnit } from '../test-support/javascript.mts';
import { callOf, identifier, memberOf, outline } from '../test-support/trees.mts';
import { make, present } from '../tree/nodes.mts';
import type { TreeNode } from '../tree/tree-types.mts';
import { calledHelper, helperTable, inlinedTrees } from './inline.mts';

function unitsOf(source: string, names: Readonly<Record<string, string>> = {}): JavascriptUnit[] {
  return javascriptUnits(source).map((unit) => ({ ...unit, name: names[unit.name] ?? unit.name }));
}

const DOUBLE = 'function double(n) { return n * 2; }';
const CALLER = 'function caller(x) { return double(x); }';

describe('calling a helper', () => {
  const x = identifier('x', 'bound');

  function helperFor(
    callee: TreeNode,
    names: Readonly<Record<string, string>>,
  ): string | undefined {
    const table = helperTable(unitsOf(DOUBLE, names));
    const scope = { table, file: 'sample.js', owner: 'Sum', inlined: 0 };
    return calledHelper(callOf(callee, x), scope)?.helper.name;
  }

  const member = memberOf(make('this'), 'double');
  const free = (value: string) => make('name', [], { binding: 'free', value, text: 'double' });

  it.each([
    ['a member of its own class', member, 'Sum.double', 'double'],
    ['a member of another class', member, 'Other.double', undefined],
    ['a top-level function', free('double'), 'double', 'double'],
    ['a qualified name', free('app.Sum#double'), 'Sum.double', 'double'],
    ['a qualified name with brackets', free('Sum#double()'), 'Sum.double', 'double'],
    ['a name of another class', free('double'), 'Other.double', undefined],
  ])('reads %s', (_name, callee, label, expected) => {
    expect(helperFor(callee, { double: label })).toBe(expected);
  });

  it('ignores a free callee with no spelling', () => {
    const unspelled = make('name', [], { binding: 'free', value: 'double' });

    expect(helperFor(unspelled, {})).toBeUndefined();
  });
});

describe('inlining helpers into their callers', () => {
  it('puts the body of a helper in place of its call', () => {
    const [, caller] = unitsOf(`${DOUBLE}\n${CALLER}`);
    const trees = inlinedTrees(unitsOf(`${DOUBLE}\n${CALLER}`));

    expect(outline(trees.get(present(caller).id))).toBe(
      'function(none,parameters(parameter(none,name:x)),block(return(binary:*(name:x,literal:2))))',
    );
  });

  it('keeps a caller that uses the result of a guarded helper', () => {
    const units = unitsOf(`
      function pick(n) { if (n) { return 1; } return 2; }
      function caller(x) { const picked = pick(x); return picked; }`);

    expect(inlinedTrees(units)).toEqual(new Map());
  });

  it('reads a helper whose body is no block as no helper', () => {
    const [helper, caller] = unitsOf(`${DOUBLE}\n${CALLER}`);
    const [type, parameters] = present(helper).tree.children;
    const bare = make('function', [present(type), present(parameters), identifier('n')]);

    const trees = inlinedTrees([{ ...present(helper), tree: bare }, present(caller)]);

    expect(trees).toEqual(new Map());
  });
});
