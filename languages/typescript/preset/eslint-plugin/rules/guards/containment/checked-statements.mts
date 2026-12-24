import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isNode } from '../../typed/node-views.mts';
import { leavesWhenOutside, type Check } from './containment-tests.mts';
import { callsThrowingGuard } from './guard-calls.mts';

type Node = TSESTree.Node;

const EXITS = new Set<string>([
  'ReturnStatement',
  'ThrowStatement',
  'ContinueStatement',
  'BreakStatement',
]);

function isNodeList(value: unknown): value is Node[] {
  return Array.isArray(value) && value.every(isNode);
}

export function statementsIn(node: Node): Node[] | undefined {
  const statements: unknown =
    node.type === AST_NODE_TYPES.SwitchCase ? node.consequent : Reflect.get(node, 'body');
  return isNodeList(statements) ? statements : undefined;
}

export function isExit(statement: Node | undefined): boolean {
  return statement !== undefined && EXITS.has(statement.type);
}

export function exitsWhenOutside(check: Check, statement: Node): boolean {
  return leavesWhenOutside(check, statement, EXITS) || callsThrowingGuard(check, statement);
}
