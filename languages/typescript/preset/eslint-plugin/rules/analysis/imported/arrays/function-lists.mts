import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { depthFirst } from '../../../../../../../../shared/traversal.mts';
import {
  isIdentifierNamed,
  nameOf,
  nodeChildren,
  nodesWithoutNested,
} from '../../../typed/node-views.mts';
import type { FunctionNode } from '../../../typed/syntax-views.mts';
import { keyOf, type Step } from '../member-steps.mts';

const FUNCTIONS = new Set<string>([
  'ArrowFunctionExpression',
  'FunctionDeclaration',
  'FunctionExpression',
]);

function splitsText(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.MemberExpression && isIdentifierNamed(node.property, 'split');
}

function valueNamed(node: TSESTree.Node, name: Step): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.Property) {
    return keyOf(node) === name ? node.value : undefined;
  }
  return node.type === AST_NODE_TYPES.VariableDeclarator && nameOf(node.id) === name
    ? (node.init ?? undefined)
    : undefined;
}

function nodesIn(node: TSESTree.Node): TSESTree.Node[] {
  return [...depthFirst(node, nodeChildren)];
}

export function makesLines(body: TSESTree.Node, step: Step | undefined): boolean {
  if (typeof step !== 'string') {
    return nodesIn(body).some(splitsText);
  }
  return nodesIn(body)
    .map((node) => valueNamed(node, step))
    .some((value) => value !== undefined && nodesIn(value).some(splitsText));
}

export function returnedValues({ body }: FunctionNode): TSESTree.Node[] {
  if (body.type !== AST_NODE_TYPES.BlockStatement) {
    return [body];
  }
  const returned = nodesWithoutNested(body, FUNCTIONS, nodeChildren)
    .filter((node) => node.type === AST_NODE_TYPES.ReturnStatement)
    .map(({ argument }) => argument);
  const values = returned.filter((value) => value !== null);
  return values.length < returned.length ? [] : values;
}
