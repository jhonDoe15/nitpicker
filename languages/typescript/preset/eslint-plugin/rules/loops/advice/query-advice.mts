import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../security/security-values.mts';
import { estreeCallView } from '../../support/io/call-views.mts';
import { wordsOf as untypedWordsOf } from '../../../../../../../shared/naming/secret-words.mts';
import { lastOf } from '../../../../../../../shared/lists/lists.mts';
import { contains, nameOf } from '../../typed/node-views.mts';
import { calleeName, isFunction } from '../../typed/syntax-views.mts';
import {
  chainArguments,
  chainFrom,
  innerCalls,
  outerCalls,
  type Call,
} from '../builders/chain-execution.mts';
import { descendants, type EnclosingLoop, type VisitorKeys } from '../shapes/loop-shapes.mts';
import { itemNames, referencedNames } from '../repeats/loop-names.mts';

export type Advice = 'query' | 'setQuery' | 'foreignKeyQuery' | 'dependentQuery';

const BATCHABLE: Readonly<Record<Advice, boolean>> = {
  query: true,
  setQuery: false,
  foreignKeyQuery: true,
  dependentQuery: false,
};

export function isBatchable(advice: Advice): boolean {
  return BATCHABLE[advice];
}

type ItemScope = { readonly items: ReadonlySet<string>; readonly keys: VisitorKeys };

const wordsOf: (name: string) => string[] = untypedWordsOf;

const SET_FUNCTIONS = new Set(['In', 'Any', 'inArray']);
const SET_KEYS = new Set(['in', '$in', '_in']);
const SET_METHODS = new Set(['whereIn', 'andWhereIn', 'orWhereIn', 'whereInIds', 'andWhereInIds']);
const READ_WORDS = new Set(['find', 'get', 'load', 'read', 'select', 'count', 'exists']);
const FOREIGN_KEY = /^[a-z][A-Za-z0-9]*Id$|_id$/u;

function operandOf(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    const name = calleeName(node.callee);
    const isSet = SET_FUNCTIONS.has(name) || SET_METHODS.has(name);
    return isSet ? node.arguments.at(-1) : undefined;
  }
  if (node.type !== AST_NODE_TYPES.Property || node.computed) {
    return undefined;
  }
  const key = nameOf(node.key);
  return key !== undefined && SET_KEYS.has(key) ? node.value : undefined;
}

function setOperands(call: Call, visitorKeys: VisitorKeys): TSESTree.Node[] {
  const calls = [call, ...innerCalls(call), ...outerCalls(call)];
  const roots = calls.flatMap((each) => {
    const args = each.type === AST_NODE_TYPES.CallExpression ? each.arguments : [];
    return [each, ...args];
  });
  return roots
    .flatMap((root) => descendants(root, visitorKeys, isFunction))
    .map(operandOf)
    .filter((operand) => operand !== undefined);
}

function isItemKeys(
  operand: TSESTree.Node,
  items: ReadonlySet<string>,
  keys: VisitorKeys,
): boolean {
  const mentionsItem = [...referencedNames(operand, keys)].some((name) => items.has(name));
  return mentionsItem && operand.type === AST_NODE_TYPES.ArrayExpression;
}

function isPropertyKey(node: TSESTree.Node): boolean {
  const { parent } = node;
  return (
    parent?.type === AST_NODE_TYPES.Property &&
    parent.key === node &&
    !parent.computed &&
    !parent.shorthand
  );
}

function usesItemOutside(
  call: Call,
  operands: readonly TSESTree.Node[],
  { items, keys }: ItemScope,
): boolean {
  return chainArguments(call)
    .flatMap((argument) => descendants(argument, keys, isFunction))
    .some(
      (node) =>
        node.type === AST_NODE_TYPES.Identifier &&
        items.has(node.name) &&
        !isPropertyKey(node) &&
        !operands.some((operand) => contains(operand, node)),
    );
}

function isItemQuery(call: Call, operands: readonly TSESTree.Node[], scope: ItemScope): boolean {
  return (
    operands.some((operand) => isItemKeys(operand, scope.items, scope.keys)) ||
    usesItemOutside(call, operands, scope)
  );
}

function hasForeignKey(call: Call, items: ReadonlySet<string>, keys: VisitorKeys): boolean {
  return chainArguments(call)
    .flatMap((argument) => descendants(argument, keys, isFunction))
    .some(
      (node) =>
        node.type === AST_NODE_TYPES.MemberExpression &&
        node.object.type === AST_NODE_TYPES.Identifier &&
        items.has(node.object.name) &&
        FOREIGN_KEY.test(nameOf(node.property) ?? ''),
    );
}

function assignedTo(call: Call): TSESTree.Node | undefined {
  const top = lastOf(chainFrom(call), call);
  const value = top.parent?.type === AST_NODE_TYPES.AwaitExpression ? top.parent : top;
  const holder = value.parent;
  return holder?.type === AST_NODE_TYPES.AssignmentExpression && holder.right === value
    ? holder.left
    : undefined;
}

function isCarried(call: Call, keys: VisitorKeys): boolean {
  const target = assignedTo(call);
  return (
    target?.type === AST_NODE_TYPES.Identifier &&
    chainArguments(call).some((argument) => referencedNames(argument, keys).has(target.name))
  );
}

function isRead(call: Call, context: Context): boolean {
  const method = estreeCallView(call, context).method;
  return method !== undefined && READ_WORDS.has(String(wordsOf(method)[0]));
}

export function adviceOf(call: Call, found: EnclosingLoop, context: Context): Advice {
  const keys = context.sourceCode.visitorKeys;
  if (isCarried(call, keys)) {
    return 'dependentQuery';
  }
  const items = itemNames(found, keys);
  const operands = setOperands(call, keys);
  if (operands.length > 0) {
    return isItemQuery(call, operands, { items, keys }) ? 'query' : 'setQuery';
  }
  return isRead(call, context) && hasForeignKey(call, items, keys) ? 'foreignKeyQuery' : 'query';
}
