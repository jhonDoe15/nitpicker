import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberRoot, nameOf } from '../../typed/node-views.mts';
import { calleeName, isFunction, literalValue } from '../../typed/syntax-views.mts';
import { chainArguments, type Call } from '../builders/chain-execution.mts';
import { namesIn } from '../repeats/loop-names.mts';
import {
  assignedBindings,
  declaredBindings,
  picksItem,
  takesPicked,
} from '../repeats/picked-items.mts';
import type { VisitorKeys } from '../shapes/loop-shapes.mts';

type Pass = { readonly nodes: readonly TSESTree.Node[]; readonly visitorKeys: VisitorKeys };

const LAST_METHODS = new Set(['at', 'slice']);
const LAST_HELPER = /^last/iu;

function isMinusOne(node: TSESTree.Node | undefined): boolean {
  return (
    node?.type === AST_NODE_TYPES.UnaryExpression &&
    node.operator === '-' &&
    literalValue(node.argument) === 1
  );
}

function isLastIndex(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.BinaryExpression &&
    node.operator === '-' &&
    literalValue(node.right) === 1 &&
    calleeName(node.left) === 'length'
  );
}

function readsRows(node: TSESTree.Node, rows: ReadonlySet<string | undefined>): boolean {
  return rows.has(nameOf(memberRoot(node)));
}

function isLastOfCall(
  call: TSESTree.CallExpression,
  rows: ReadonlySet<string | undefined>,
): boolean {
  const { callee, arguments: given } = call;
  if (LAST_HELPER.test(calleeName(callee))) {
    return given.some((argument) => readsRows(argument, rows));
  }
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    LAST_METHODS.has(calleeName(callee)) &&
    isMinusOne(given[0]) &&
    readsRows(callee.object, rows)
  );
}

function isLastRow(node: TSESTree.Node, rows: ReadonlySet<string | undefined>): boolean {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return isLastOfCall(node, rows);
  }
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    node.computed &&
    isLastIndex(node.property) &&
    readsRows(node.object, rows)
  );
}

export function startsAfterLastRow(
  call: Call,
  rows: ReadonlySet<string | undefined>,
  { nodes, visitorKeys }: Pass,
): boolean {
  const inputs = chainArguments(call);
  const declared = declaredBindings(nodes);
  const read = new Set<string | undefined>(
    inputs.flatMap((input) => [...namesIn(input, visitorKeys)]),
  );
  return (
    !takesPicked(inputs, declared, { picks: picksItem, visitorKeys }) &&
    assignedBindings(nodes)
      .filter(({ target }) => read.has(nameOf(target)))
      .some(({ value }) =>
        takesPicked([value], declared, { picks: (node) => isLastRow(node, rows), visitorKeys }),
      )
  );
}
