import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../analysis/constant-resolution.mts';
import { ancestorsOf, isNode, variableNamed } from '../typed/node-views.mts';
import { unwrapOf } from '../typed/syntax-views.mts';
import {
  CONTAINMENT_WRAPPERS,
  INSIDE,
  leavesWhenOutside,
  OUTSIDE,
  proves,
  type Check,
  type ContainmentScope,
} from './containment/containment-tests.mts';
import { callsThrowingGuard } from './containment/throwing-helpers.mts';

export { CONTAINMENT_WRAPPERS, type ContainmentScope } from './containment/containment-tests.mts';

type Node = TSESTree.Node;
const EXITS = new Set<string>([
  'ReturnStatement',
  'ThrowStatement',
  'ContinueStatement',
  'BreakStatement',
]);

function checksBefore(check: Check, statements: readonly Node[], child: Node): boolean {
  const earlier = statements.slice(0, Math.max(statements.indexOf(child), 0));
  return earlier.some(
    (statement) =>
      leavesWhenOutside(check, statement, EXITS) || callsThrowingGuard(check, statement),
  );
}

function isNodeList(value: unknown): value is Node[] {
  return Array.isArray(value) && value.every(isNode);
}

function guards(check: Check, node: Node, child: Node): boolean {
  if (node.type === AST_NODE_TYPES.IfStatement && node.consequent === child) {
    return proves(check, node.test, INSIDE);
  }
  const statements: unknown =
    node.type === AST_NODE_TYPES.SwitchCase ? node.consequent : Reflect.get(node, 'body');
  return isNodeList(statements) && checksBefore(check, statements, child);
}

export function isContained(scope: ContainmentScope, sink: Node, argument: Node): boolean {
  const target = unwrapOf(argument, CONTAINMENT_WRAPPERS);
  const variable =
    target.type === AST_NODE_TYPES.Identifier ? variableNamed(scope.sourceCode, target) : undefined;
  if (variable === undefined) {
    return false;
  }
  const path = [sink, ...ancestorsOf(sink)];
  const ownerIndex = path.findIndex(isFunctionNode);
  const within = ownerIndex === -1 ? path : path.slice(0, ownerIndex + 1);
  const check = { ...scope, variable };
  return within.some((node, index) => {
    const child = within[index - 1];
    return child !== undefined && guards(check, node, child);
  });
}
