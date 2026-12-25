import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../typed/node-views.mts';
import { ancestorsOf } from '../analysis/ancestry/ancestry.mts';
import { chainOf } from '../../../../../../shared/traversal.mts';
export { plainText } from '../typed/node-views.mts';

const FILTERS = new Set(['filter', 'find', 'findLast', 'some', 'every']);
const TEST_PARENTS = new Set<string>([
  AST_NODE_TYPES.IfStatement,
  AST_NODE_TYPES.ConditionalExpression,
  AST_NODE_TYPES.WhileStatement,
  AST_NODE_TYPES.DoWhileStatement,
]);

function isTransparent(parent: TSESTree.Node): boolean {
  if (parent.type === AST_NODE_TYPES.UnaryExpression) {
    return parent.operator === '!';
  }
  return (
    parent.type === AST_NODE_TYPES.LogicalExpression ||
    parent.type === AST_NODE_TYPES.TSNonNullExpression
  );
}

type Link = { readonly child: TSESTree.Node; readonly parent: TSESTree.Node };

function links(node: TSESTree.Node): Link[] {
  const found: Link[] = [];
  let child = node;
  for (const parent of ancestorsOf(node)) {
    found.push({ child, parent });
    child = parent;
  }
  return found;
}

function isBooleanArgument(parent: TSESTree.Node, child: TSESTree.Node): boolean {
  return (
    parent.type === AST_NODE_TYPES.CallExpression &&
    nameOf(parent.callee) === 'Boolean' &&
    parent.arguments[0] === child
  );
}

function isPredicateBody(parent: TSESTree.Node, child: TSESTree.Node): boolean {
  const call = parent.parent;
  return (
    parent.type === AST_NODE_TYPES.ArrowFunctionExpression &&
    parent.body === child &&
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.arguments[0] === parent &&
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    FILTERS.has(nameOf(call.callee.property) ?? '')
  );
}

export function conditionRoot(node: TSESTree.Node): TSESTree.Node | undefined {
  for (const { child, parent } of links(node)) {
    if (TEST_PARENTS.has(parent.type)) {
      return 'test' in parent && parent.test === child ? child : undefined;
    }
    if (isBooleanArgument(parent, child) || isPredicateBody(parent, child)) {
      return child;
    }
    if (!isTransparent(parent)) {
      return undefined;
    }
  }
  return undefined;
}

const VALUE_PARENTS = new Set<string>([
  AST_NODE_TYPES.VariableDeclarator,
  AST_NODE_TYPES.ReturnStatement,
  AST_NODE_TYPES.ArrowFunctionExpression,
]);

export function presenceRoot(node: TSESTree.Node): TSESTree.Node | undefined {
  const condition = conditionRoot(node);
  if (condition !== undefined) {
    return condition;
  }
  for (const { child, parent } of links(node)) {
    if (VALUE_PARENTS.has(parent.type)) {
      return child;
    }
    if (!isTransparent(parent)) {
      return undefined;
    }
  }
  return undefined;
}

export function statementsOf(holder: TSESTree.Node | undefined): readonly TSESTree.Node[] {
  if (holder?.type === AST_NODE_TYPES.BlockStatement || holder?.type === AST_NODE_TYPES.Program) {
    return holder.body;
  }
  return holder?.type === AST_NODE_TYPES.SwitchCase ? holder.consequent : [];
}

export function siblingsAfter(node: TSESTree.Node): TSESTree.Node[] {
  const list = statementsOf(node.parent);
  return list.slice(list.indexOf(node) + 1);
}

export function enclosingStatement(node: TSESTree.Node): TSESTree.Node {
  const holders = new Set<string>([
    AST_NODE_TYPES.BlockStatement,
    AST_NODE_TYPES.Program,
    AST_NODE_TYPES.SwitchCase,
  ]);
  return chainOf<TSESTree.Node>(node, (current) =>
    current.parent !== undefined && !holders.has(current.parent.type) ? current.parent : undefined,
  ).reduce((_inner, outer) => outer, node);
}
