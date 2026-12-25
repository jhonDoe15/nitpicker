import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  ASSERTION_FORMS,
  isFunction,
  unwrapOf,
  type FunctionNode,
} from '../typed/syntax-views.mts';
import { nameOf, nodeChildren } from '../typed/node-views.mts';
import { depthFirst } from '../../../../../../shared/traversal.mts';

export type Comparator = {
  readonly fn: FunctionNode;
  readonly left: string;
  readonly right: string;
};

export type Branch = {
  readonly test: TSESTree.Expression;
  readonly outcome: TSESTree.Node | undefined;
  readonly otherwise: TSESTree.Node | undefined;
  readonly node: TSESTree.Node;
};

export function comparatorOf(fn: FunctionNode): Comparator | undefined {
  const [left, right, ...rest] = fn.params;
  return left?.type === AST_NODE_TYPES.Identifier &&
    right?.type === AST_NODE_TYPES.Identifier &&
    rest.length === 0
    ? { fn, left: left.name, right: right.name }
    : undefined;
}

function ownNodes(fn: FunctionNode): Iterable<TSESTree.Node> {
  return depthFirst<TSESTree.Node>(fn.body, (node) => (isFunction(node) ? [] : nodeChildren(node)));
}

export function returnedValues(fn: FunctionNode): TSESTree.Expression[] {
  if (fn.body.type !== AST_NODE_TYPES.BlockStatement) {
    return [fn.body];
  }
  const values: TSESTree.Expression[] = [];
  for (const node of ownNodes(fn)) {
    if (node.type === AST_NODE_TYPES.ReturnStatement && node.argument) {
      values.push(node.argument);
    }
  }
  const last = fn.body.body.at(-1);
  return last?.type === AST_NODE_TYPES.ReturnStatement ? values : [];
}

function conditionalArms(node: TSESTree.Node): TSESTree.Node[] {
  const value = unwrapOf(node, ASSERTION_FORMS);
  return value.type === AST_NODE_TYPES.ConditionalExpression
    ? [value.consequent, value.alternate]
    : [];
}

export function outcomesOf(node: TSESTree.Node): TSESTree.Node[] {
  const outcomes: TSESTree.Node[] = [];
  for (const item of depthFirst(node, conditionalArms)) {
    if (conditionalArms(item).length === 0) {
      outcomes.push(unwrapOf(item, ASSERTION_FORMS));
    }
  }
  return outcomes;
}

export function numberOf(node: TSESTree.Node): number | undefined {
  let sign = 1;
  const pending = [node];
  for (const item of pending) {
    if (item.type === AST_NODE_TYPES.Literal && typeof item.value === 'number') {
      return sign * item.value;
    }
    if (item.type === AST_NODE_TYPES.UnaryExpression && item.operator === '-') {
      sign = -sign;
      pending.push(item.argument);
    }
  }
  return undefined;
}

export function isNonZeroNumber(node: TSESTree.Node): boolean {
  const value = numberOf(node);
  return value !== undefined && value !== 0;
}

function soleReturn(node: TSESTree.Node): TSESTree.Node | undefined {
  const pending = [node];
  for (const item of pending) {
    if (item.type === AST_NODE_TYPES.ReturnStatement) {
      return item.argument ?? undefined;
    }
    if (item.type === AST_NODE_TYPES.BlockStatement && item.body.length === 1 && item.body[0]) {
      pending.push(item.body[0]);
    }
  }
  return undefined;
}

function ifBranch(node: TSESTree.IfStatement): Branch {
  return {
    test: node.test,
    outcome: soleReturn(node.consequent),
    otherwise: node.alternate === null ? undefined : soleReturn(node.alternate),
    node,
  };
}

function valueBranch(value: TSESTree.Node): Branch | undefined {
  const node = unwrapOf(value, ASSERTION_FORMS);
  return node.type === AST_NODE_TYPES.ConditionalExpression
    ? { test: node.test, outcome: node.consequent, otherwise: node.alternate, node }
    : undefined;
}

export function firstDecision({ body }: FunctionNode): Branch | undefined {
  if (body.type !== AST_NODE_TYPES.BlockStatement) {
    return valueBranch(body);
  }
  const [first, next] = body.body.filter(
    (statement) => statement.type !== AST_NODE_TYPES.VariableDeclaration,
  );
  if (first?.type !== AST_NODE_TYPES.IfStatement) {
    const returned = first === undefined ? undefined : soleReturn(first);
    return returned === undefined ? undefined : valueBranch(returned);
  }
  const branch = ifBranch(first);
  return first.alternate === null && next !== undefined
    ? { ...branch, otherwise: soleReturn(next) }
    : branch;
}

export function branchesOf(fn: FunctionNode): Branch[] {
  const branches: Branch[] = [];
  for (const node of ownNodes(fn)) {
    if (node.type === AST_NODE_TYPES.ConditionalExpression) {
      branches.push({
        test: node.test,
        outcome: node.consequent,
        otherwise: node.alternate,
        node,
      });
    } else if (node.type === AST_NODE_TYPES.IfStatement) {
      branches.push(ifBranch(node));
    }
  }
  return branches;
}

function isCallOf(node: TSESTree.Node, owner: string, method: string): boolean {
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    nameOf(node.callee.object) === owner &&
    nameOf(node.callee.property) === method
  );
}

function spreadSource(value: TSESTree.ArrayExpression): TSESTree.Node | boolean {
  const [only, ...rest] = value.elements;
  return rest.length === 0 && only?.type === AST_NODE_TYPES.SpreadElement ? only.argument : false;
}

function callStep(value: TSESTree.CallExpression): TSESTree.Node | boolean {
  if (isCallOf(value, 'Object', 'keys')) {
    return true;
  }
  if (isCallOf(value, 'Array', 'from')) {
    return value.arguments[0] ?? false;
  }
  return (
    value.callee.type === AST_NODE_TYPES.MemberExpression &&
    nameOf(value.callee.property) === 'keys' &&
    value.arguments.length === 0
  );
}

function uniqueStep(value: TSESTree.Node): TSESTree.Node | boolean {
  if (value.type === AST_NODE_TYPES.NewExpression) {
    return nameOf(value.callee) === 'Set';
  }
  if (value.type === AST_NODE_TYPES.ArrayExpression) {
    return spreadSource(value);
  }
  return value.type === AST_NODE_TYPES.CallExpression && callStep(value);
}

function isUniqueSource(node: TSESTree.Node): boolean {
  const pending = [node];
  for (const item of pending) {
    const step = uniqueStep(unwrapOf(item, ASSERTION_FORMS));
    if (typeof step === 'boolean') {
      return step;
    }
    pending.push(step);
  }
  return false;
}

export function sortsUniqueItems(receiver: TSESTree.Node, comparatorText: string): boolean {
  const value = unwrapOf(receiver, ASSERTION_FORMS);
  return (
    isUniqueSource(value) ||
    (isCallOf(value, 'Object', 'entries') &&
      comparatorText.includes('[0]') &&
      !comparatorText.includes('[1]'))
  );
}
