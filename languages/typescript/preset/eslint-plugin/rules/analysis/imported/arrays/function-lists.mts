import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { chainOf, depthFirst } from '../../../../../../../../shared/traversal.mts';
import {
  isIdentifierNamed,
  nameOf,
  nodeChildren,
  nodesWithoutNested,
} from '../../../typed/node-views.mts';
import type { FunctionNode } from '../../../typed/syntax-views.mts';
import { keyOf, memberStep, type Step } from '../member-steps.mts';

const FUNCTIONS = new Set<string>([
  'ArrowFunctionExpression',
  'FunctionDeclaration',
  'FunctionExpression',
]);

function splitsText(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.MemberExpression && isIdentifierNamed(node.property, 'split');
}

function valueNamed(node: TSESTree.Node, name: string): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.Property) {
    return keyOf(node) === name ? node.value : undefined;
  }
  if (node.type === AST_NODE_TYPES.VariableDeclarator) {
    return nameOf(node.id) === name ? (node.init ?? undefined) : undefined;
  }
  return node.type === AST_NODE_TYPES.AssignmentExpression && assignedName(node.left) === name
    ? node.right
    : undefined;
}

function assignedName(target: TSESTree.Node): Step | undefined {
  return target.type === AST_NODE_TYPES.MemberExpression ? memberStep(target) : nameOf(target);
}

function nodesIn(node: TSESTree.Node): TSESTree.Node[] {
  return [...depthFirst(node, nodeChildren)];
}

function rootName(value: TSESTree.Node): string | undefined {
  const [root] = chainOf<TSESTree.Node>(value, (node) => {
    if (node.type === AST_NODE_TYPES.CallExpression) {
      return node.callee;
    }
    return node.type === AST_NODE_TYPES.MemberExpression ? node.object : undefined;
  }).slice(-1);
  return nameOf(root);
}

export function makesLines(body: TSESTree.Node, step: Step | undefined): boolean {
  const nodes = nodesIn(body);
  if (typeof step !== 'string') {
    return nodes.some(splitsText);
  }
  const names = new Set([step]);
  for (const name of names) {
    const values = nodes
      .map((node) => valueNamed(node, name))
      .filter((value) => value !== undefined);
    if (values.some((value) => nodesIn(value).some(splitsText))) {
      return true;
    }
    for (const root of values.map(rootName).filter((root) => root !== undefined)) {
      names.add(root);
    }
  }
  return false;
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
