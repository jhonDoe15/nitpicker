import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { identifierName, memberRoot, nameOf } from '../../../typed/node-views.mts';
import { contains } from '../../../analysis/ancestry/ancestry.mts';
import { isFunction, literalValue } from '../../../typed/syntax-views.mts';
import { targetNames, writtenTarget } from '../../bounded/pass-changes.mts';
import { chainArguments, type Call } from '../../builders/chain-execution.mts';
import {
  isConsumingCall,
  isReference,
  patternNames,
  referencedNames,
} from '../../repeats/loop-names.mts';
import { intoFunctions } from '../../repeats/polling-loops.mts';
import { descendants } from '../../shapes/loop-shapes.mts';
import { pageOffsets, pageSizes } from '../page-reads.mts';
import {
  countersOf,
  declaredValue,
  isPageNumber,
  isSameAmount,
  type Pass,
} from './page-numbers.mts';

const COUNTS_UP = new Set(['<', '<=']);
const COUNTS_DOWN_TO = new Set(['>', '>=']);

function changedNames({ nodes }: Pass): ReadonlySet<string> {
  return new Set(
    nodes.flatMap((node) => {
      if (node.type === AST_NODE_TYPES.VariableDeclarator) {
        return patternNames(node.id);
      }
      const target = writtenTarget(node);
      return target === undefined ? [] : targetNames(target);
    }),
  );
}

function isSteadyBound(bound: TSESTree.Node, pass: Pass): boolean {
  const { visitorKeys } = pass;
  const changed = changedNames(pass);
  const calls = descendants(bound, visitorKeys, isFunction).filter(
    (node) => node.type === AST_NODE_TYPES.CallExpression,
  );
  return (
    calls.every(({ callee }) => nameOf(memberRoot(callee)) === 'Math') &&
    [...referencedNames(bound, visitorKeys)].every((name) => !changed.has(name))
  );
}

function testsCount(pass: Pass, counters: ReadonlySet<string>): boolean {
  const test = pass.loop.test ?? undefined;
  if (test?.type !== AST_NODE_TYPES.BinaryExpression) {
    return false;
  }
  const { operator, left, right } = test;
  const sides: readonly (readonly [TSESTree.Node, TSESTree.Node])[] = [
    ...(COUNTS_UP.has(operator) ? [[left, right] as const] : []),
    ...(COUNTS_DOWN_TO.has(operator) ? [[right, left] as const] : []),
  ];
  return sides.some(
    ([counter, bound]) => counters.has(identifierName(counter) ?? '') && isSteadyBound(bound, pass),
  );
}

function isProductOfPage(
  value: TSESTree.Node,
  { counters, sizes }: { counters: ReadonlySet<string>; sizes: readonly TSESTree.Node[] },
): boolean {
  if (value.type !== AST_NODE_TYPES.BinaryExpression || value.operator !== '*') {
    return false;
  }
  const { left, right } = value;
  return (
    [
      [left, right],
      [right, left],
    ] as const
  ).some(
    ([page, size]) =>
      isPageNumber(page, counters) && sizes.some((each) => isSameAmount(each, size)),
  );
}

export function isCountedPage(call: Call, pass: Pass): boolean {
  const { visitorKeys } = pass;
  const counters = countersOf(pass);
  if (!testsCount(pass, counters)) {
    return false;
  }
  const sizes = pageSizes(call, visitorKeys);
  const offsets = pageOffsets(call, visitorKeys).filter((offset) =>
    isProductOfPage(declaredValue(offset, pass), { counters, sizes }),
  );
  if (offsets.length === 0 || sizes.some((size) => literalValue(size) === 1)) {
    return false;
  }
  const values = offsets.flatMap((offset) => [offset, declaredValue(offset, pass)]);
  const changed = changedNames(pass);
  return !chainArguments(call)
    .flatMap((argument) => descendants(argument, visitorKeys, intoFunctions))
    .some(
      (node) =>
        !values.some((value) => contains(value, node)) &&
        (isConsumingCall(node) || (isReference(node) && changed.has(node.name))),
    );
}
