import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Rule } from 'eslint';
import { withReportFilter } from '../../../../rule-hints.mts';
import { isNode } from '../../../../../eslint-plugin/rules/typed/node-views.mts';
import { chainOf } from '../../../../../../../../shared/traversal.mts';
import {
  appendingMethods,
  callbackOf,
  isJsxChild,
  isTupleTyped,
  type SourceContext,
} from './record-types.mts';

type Node = TSESTree.Node;
type ArrayItem = TSESTree.ArrayExpression['elements'][number];

function branchesOf(node: ArrayItem): ArrayItem[] {
  if (node?.type === AST_NODE_TYPES.ConditionalExpression) {
    return [node.consequent, node.alternate];
  }
  return node?.type === AST_NODE_TYPES.LogicalExpression ? [node.left, node.right] : [];
}

function isElementItem(node: ArrayItem): boolean {
  const pending = [node];
  for (const item of pending) {
    if (item?.type === AST_NODE_TYPES.JSXElement || item?.type === AST_NODE_TYPES.JSXFragment) {
      return true;
    }
    for (const branch of branchesOf(item)) {
      pending.push(branch);
    }
  }
  return false;
}

function isBranchOf(child: Node, parent: Node): boolean {
  return (
    parent.type === AST_NODE_TYPES.LogicalExpression ||
    (parent.type === AST_NODE_TYPES.ConditionalExpression && parent.test !== child)
  );
}

function arrayHolding(element: Node): TSESTree.ArrayExpression | undefined {
  const items = chainOf<Node>(element, (item) =>
    item.parent !== undefined && isBranchOf(item, item.parent) ? item.parent : undefined,
  );
  const holder = items.at(-1)?.parent;
  return holder?.type === AST_NODE_TYPES.ArrayExpression ? holder : undefined;
}

const labelItems = new Set<string>([
  AST_NODE_TYPES.Literal,
  AST_NODE_TYPES.TemplateLiteral,
  AST_NODE_TYPES.CallExpression,
  AST_NODE_TYPES.MemberExpression,
  AST_NODE_TYPES.Identifier,
]);
const iteratorMethods = new Set(['map', 'flatMap']);

function isLabel(item: ArrayItem): boolean {
  if (item === null || !labelItems.has(item.type)) {
    return false;
  }
  if (item.type === AST_NODE_TYPES.Literal) {
    return item.value !== null;
  }
  return item.type !== AST_NODE_TYPES.Identifier || item.name !== 'undefined';
}

function isNamedCall(node: Node | undefined, names: ReadonlySet<string>): boolean {
  return (
    node?.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    !node.callee.computed &&
    node.callee.property.type === AST_NODE_TYPES.Identifier &&
    names.has(node.callee.property.name)
  );
}

function isDataPlace(array: TSESTree.ArrayExpression): boolean {
  const { parent } = array;
  if (parent.type === AST_NODE_TYPES.ArrayExpression) {
    return !isJsxChild(parent);
  }
  if (isNamedCall(parent, appendingMethods)) {
    return true;
  }
  const callback = callbackOf(array);
  const call = callback?.parent;
  return (
    call !== undefined &&
    isNamedCall(call, iteratorMethods) &&
    call.type === AST_NODE_TYPES.CallExpression &&
    call.arguments[0] === callback &&
    !isJsxChild(call)
  );
}

function isPair(array: TSESTree.ArrayExpression): boolean {
  const [first, second] = array.elements;
  return (
    array.elements.length === 2 &&
    first !== undefined &&
    second !== undefined &&
    ((isLabel(first) && isElementItem(second)) || (isElementItem(first) && isLabel(second))) &&
    isDataPlace(array)
  );
}

function isRecordItem(context: SourceContext, node: unknown): boolean {
  if (!isNode(node)) {
    return false;
  }
  const array = arrayHolding(node);
  return array !== undefined && (isPair(array) || isTupleTyped(context, array));
}

export function outsideRecords(rule: Rule.RuleModule): Rule.RuleModule {
  return withReportFilter(rule, (context) => (descriptor) => {
    return 'node' in descriptor && isRecordItem(context, descriptor.node) ? undefined : descriptor;
  });
}
