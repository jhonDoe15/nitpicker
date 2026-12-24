import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../shared/lists/lists.mts';
import { expandsFully as untypedExpandsFully } from '../../../../../../shared/traversal.mts';

const LEAVES = new Set<string>([
  AST_NODE_TYPES.Literal,
  AST_NODE_TYPES.Identifier,
  AST_NODE_TYPES.ArrowFunctionExpression,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ThisExpression,
]);

type Parts = readonly TSESTree.Node[] | undefined;

const expandsFully: (root: TSESTree.Node, children: (node: TSESTree.Node) => Parts) => boolean =
  untypedExpandsFully;

function propertyValue(property: TSESTree.ObjectLiteralElement): Parts {
  if (property.type !== AST_NODE_TYPES.Property || property.computed) {
    return undefined;
  }
  return property.kind === 'init' ? [property.value] : [];
}

function elementParts(node: TSESTree.ArrayExpression): Parts {
  const parts: TSESTree.Node[] = [];
  for (const element of node.elements) {
    if (element === null || element.type === AST_NODE_TYPES.SpreadElement) {
      return undefined;
    }
    parts.push(element);
  }
  return parts;
}

function propertyParts(node: TSESTree.ObjectExpression): Parts {
  const parts: TSESTree.Node[] = [];
  for (const property of node.properties) {
    const value = propertyValue(property);
    if (value === undefined) {
      return undefined;
    }
    appendAll(parts, value);
  }
  return parts;
}

function isInertLeaf(node: TSESTree.Node): boolean {
  return (
    LEAVES.has(node.type) ||
    (node.type === AST_NODE_TYPES.TemplateLiteral && node.expressions.length === 0) ||
    (node.type === AST_NODE_TYPES.UnaryExpression &&
      node.operator === '-' &&
      node.argument.type === AST_NODE_TYPES.Literal)
  );
}

function partsOf(node: TSESTree.Node): Parts {
  if (
    node.type === AST_NODE_TYPES.TSAsExpression ||
    node.type === AST_NODE_TYPES.TSSatisfiesExpression ||
    node.type === AST_NODE_TYPES.TSNonNullExpression ||
    node.type === AST_NODE_TYPES.TSTypeAssertion
  ) {
    return [node.expression];
  }
  if (node.type === AST_NODE_TYPES.ArrayExpression) {
    return elementParts(node);
  }
  if (node.type === AST_NODE_TYPES.ObjectExpression) {
    return propertyParts(node);
  }
  return isInertLeaf(node) ? [] : undefined;
}

export function isInertValue(node: TSESTree.Node): boolean {
  return expandsFully(node, partsOf);
}
