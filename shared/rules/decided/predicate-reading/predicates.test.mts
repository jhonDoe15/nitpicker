import { describe, expect, it } from 'vitest';
import {
  binary,
  block,
  call,
  free,
  functionOf,
  local,
  node,
  NONE,
  num,
} from '../test-support/flow-nodes.mts';
import type { DecidedUnit, FlowNode } from '../typed/decided-types.mts';
import { predicateTable, withPredicates } from './predicates.mts';
import { shadowedNames } from './shadowing.mts';

const x = local('x');
const parameter = node('parameter', {}, NONE, x);
const helper: DecidedUnit = {
  id: 'big',
  file: 'app/a.py',
  name: 'isBig(n)',
  final: true,
  tree: node(
    'function',
    {},
    NONE,
    node('parameters', {}, parameter),
    block(node('return', {}, binary('>', x, num('10')))),
  ),
};

function expanded(site: FlowNode): FlowNode | undefined {
  const unit = { ...helper, id: 'f', name: 'f()', tree: functionOf(node('evaluate', {}, site)) };
  const table = predicateTable([helper]);
  return withPredicates(unit.tree, { table, unit }).children[2]?.children[0]?.children[0];
}

describe('a call replaced by the helper it names', () => {
  const site = call(free('isBig'), local('y'));

  it('keeps the place and the source of the call', () => {
    const found = expanded({ ...site, start: 3, end: 4 });

    expect([found?.text, found?.start, found?.end, found?.helper?.name]).toEqual([
      'isBig(y)',
      3,
      4,
      'isBig',
    ]);
  });

  it('has no place or source when the call has none', () => {
    const found = expanded({ kind: 'call', children: site.children });

    expect([found?.kind, found !== undefined && 'text' in found, found?.start]).toEqual([
      'binary',
      false,
      undefined,
    ]);
  });
});

describe('the names a unit shadows', () => {
  it('include a local Kotlin function', () => {
    const declaration = node('statement', {
      value: 'function_declaration: private fun check(a: Int)',
    });

    expect(shadowedNames(functionOf(declaration))).toEqual(new Set(['check']));
  });
});
