import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { stringValue } from '../../analysis/constant-resolution.mts';
import { depthFirst } from '../../../../../../../shared/traversal.mts';

type Node = TSESTree.Node;

const DOT_PATTERN = String.raw`\.`;
const REPLACES = new Set(['replace', 'replaceAll']);

function matchesEveryDot(method: string, search: Node | undefined): boolean {
  if (search?.type !== AST_NODE_TYPES.Literal) {
    return false;
  }
  if ('regex' in search) {
    const { pattern, flags } = search.regex;
    return pattern === DOT_PATTERN && flags.includes('g') && !flags.includes('y');
  }
  return method === 'replaceAll' && search.value === '.';
}

export function removesEveryDot(node: Node): boolean {
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const { callee } = node;
  if (callee.type !== AST_NODE_TYPES.MemberExpression || callee.computed) {
    return false;
  }
  const method = callee.property.name;
  const [search, replacement] = node.arguments;
  const text = stringValue(replacement);
  return REPLACES.has(method) && matchesEveryDot(method, search) && !/[.$]/.test(text ?? '.');
}

function concatenationOperands(node: Node): Node[] {
  return node.type === AST_NODE_TYPES.BinaryExpression && node.operator === '+'
    ? [node.left, node.right]
    : [];
}

function literalTexts(node: Node): string[] {
  if (node.type === AST_NODE_TYPES.TemplateLiteral) {
    return node.quasis.map(({ value }) => value.cooked).filter((text) => text !== null);
  }
  return concatenationOperands(node).length === 0
    ? []
    : [...depthFirst<Node>(node, concatenationOperands)].flatMap((leaf) => stringValue(leaf) ?? []);
}

export function dotsSurround(node: Node): boolean {
  const texts = literalTexts(node);
  const first = texts.findIndex((text) => text.endsWith('.'));
  return first !== -1 && texts.slice(first + 1).some((text) => text.startsWith('.'));
}
