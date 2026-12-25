import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, type VisitorKeys } from '../../typed/node-views.mts';
import { calleeName, isFunction } from '../../typed/syntax-views.mts';
import { lastOf } from '../../../../../../../shared/lists/lists.mts';
import { descendants } from '../shapes/loop-shapes.mts';
import {
  chainArguments,
  chainFrom,
  innerCalls,
  outerCalls,
  type Call,
} from '../builders/chain-execution.mts';

const PAGE_KEYS = new Set<string | undefined>([
  'take',
  'limit',
  'batchSize',
  'pageSize',
  'perPage',
  'per_page',
  'first',
  'size',
]);
const PAGE_METHODS = new Set(['take', 'limit', 'top']);
const OFFSET_KEYS = new Set<string | undefined>(['skip', 'offset', 'page']);
const OFFSET_METHODS = new Set(['skip', 'offset', 'range']);

function optionValues(
  call: Call,
  keys: ReadonlySet<string | undefined>,
  visitorKeys: VisitorKeys,
): TSESTree.Node[] {
  return chainArguments(call)
    .flatMap((argument) => descendants(argument, visitorKeys, isFunction))
    .filter((node) => node.type === AST_NODE_TYPES.Property)
    .filter(({ computed, key }) => !computed && keys.has(nameOf(key)))
    .map(({ value }) => value);
}

function stepValues(
  calls: readonly Call[],
  methods: ReadonlySet<string | undefined>,
): TSESTree.Node[] {
  return calls
    .filter((call) => call.type === AST_NODE_TYPES.CallExpression)
    .filter(
      ({ callee }) =>
        callee.type === AST_NODE_TYPES.MemberExpression && methods.has(calleeName(callee)),
    )
    .flatMap((call) => call.arguments.slice(0, 1));
}

function chainCalls(call: Call): Call[] {
  return [...innerCalls(call), call, ...outerCalls(call)];
}

export function pageOffsets(call: Call, visitorKeys: VisitorKeys): TSESTree.Node[] {
  return [
    ...optionValues(call, OFFSET_KEYS, visitorKeys),
    ...stepValues(chainCalls(call), OFFSET_METHODS),
  ];
}

export function pageSizes(call: Call, visitorKeys: VisitorKeys): TSESTree.Node[] {
  return [
    ...optionValues(call, PAGE_KEYS, visitorKeys),
    ...stepValues(chainCalls(call), PAGE_METHODS),
  ];
}

export function takesPage(call: Call, visitorKeys: VisitorKeys): boolean {
  return (
    stepValues(outerCalls(call), PAGE_METHODS).length > 0 ||
    optionValues(call, PAGE_KEYS, visitorKeys).length > 0
  );
}

export function resultTarget(call: Call): TSESTree.Node | undefined {
  const top = lastOf(chainFrom(call), call);
  const value = top.parent?.type === AST_NODE_TYPES.AwaitExpression ? top.parent : top;
  const holder = value.parent;
  if (holder?.type === AST_NODE_TYPES.VariableDeclarator && holder.init === value) {
    return holder.id;
  }
  return holder?.type === AST_NODE_TYPES.AssignmentExpression ? holder.left : undefined;
}
