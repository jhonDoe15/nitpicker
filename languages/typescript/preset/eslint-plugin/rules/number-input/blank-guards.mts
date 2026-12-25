import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, type SourceCode } from '../typed/node-views.mts';
import { ancestorsOf, variableNamed } from '../analysis/ancestry/ancestry.mts';
import { depthFirst } from '../../../../../../shared/traversal.mts';
import { isFunction } from '../typed/syntax-views.mts';
import { syntaxChildren } from '../decided/syntax.mts';

const BLANK_MEMBERS = new Set(['trim', 'trimStart', 'trimEnd', 'length']);
const CHECKS = new Set(['isNaN', 'isFinite', 'isInteger', 'isSafeInteger']);
const FLIPPED: Readonly<Record<string, string | undefined>> = {
  '<': '>',
  '>': '<',
  '<=': '>=',
  '>=': '<=',
};
const ZERO_EXCLUDING_BOUNDS: Readonly<Record<string, number | undefined>> = {
  '>': 0,
  '>=': 1,
  '<': 1,
  '<=': 0,
};
const SHAPES = [
  /^process\.env\./u,
  /^import\.meta\.env\./u,
  /^(?:req|request|ctx)\.(?:query|params|body)\b/u,
  /\bsearchParams\.get\(/u,
  /\bformData\.get\(/u,
  /\.(?:getString|getOptionalString)\(/u,
];

export function hasInputShape(text: string): boolean {
  return SHAPES.some((shape) => shape.test(text.replaceAll('?.', '.')));
}

function enclosing(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Node {
  return ancestorsOf(node).find(isFunction) ?? sourceCode.ast;
}

function comparesEmpty(parent: TSESTree.Node): boolean {
  return (
    parent.type === AST_NODE_TYPES.BinaryExpression &&
    [parent.left, parent.right].some(
      (side) => side.type === AST_NODE_TYPES.Literal && side.value === '',
    )
  );
}

function testsBlank(parent: TSESTree.Node, node: TSESTree.Node): boolean {
  if (parent.type === AST_NODE_TYPES.UnaryExpression) {
    return parent.operator === '!';
  }
  if (parent.type === AST_NODE_TYPES.LogicalExpression) {
    return true;
  }
  if (
    parent.type === AST_NODE_TYPES.IfStatement ||
    parent.type === AST_NODE_TYPES.ConditionalExpression
  ) {
    return parent.test === node;
  }
  if (parent.type === AST_NODE_TYPES.MemberExpression) {
    return parent.object === node && BLANK_MEMBERS.has(String(nameOf(parent.property)));
  }
  return comparesEmpty(parent);
}

function isBlankTest(sourceCode: SourceCode, node: TSESTree.Node, target: string): boolean {
  if (sourceCode.getText(node).replaceAll('?.', '.') !== target.replaceAll('?.', '.')) {
    return false;
  }
  const { parent } = node;
  return parent !== undefined && testsBlank(parent, node);
}

export function isBlankChecked(
  sourceCode: SourceCode,
  coercion: TSESTree.Node,
  value: TSESTree.Node,
): boolean {
  const target = sourceCode.getText(value);
  return [...depthFirst<TSESTree.Node>(enclosing(sourceCode, coercion), syntaxChildren)].some(
    (node) => node !== value && isBlankTest(sourceCode, node, target),
  );
}

function isSelfComparison(node: TSESTree.BinaryExpression): boolean {
  return (
    (node.operator === '!==' || node.operator === '===') &&
    node.left.type === AST_NODE_TYPES.Identifier &&
    node.right.type === AST_NODE_TYPES.Identifier &&
    node.left.name === node.right.name
  );
}

function isNumberCheck(callee: TSESTree.Expression): boolean {
  const name = nameOf(callee.type === AST_NODE_TYPES.MemberExpression ? callee.property : callee);
  return name !== undefined && CHECKS.has(name);
}

function checkedBy(reference: TSESLint.Scope.Reference): boolean {
  const { parent } = reference.identifier;
  if (parent.type === AST_NODE_TYPES.BinaryExpression) {
    return isSelfComparison(parent);
  }
  if (
    parent.type !== AST_NODE_TYPES.CallExpression ||
    parent.arguments[0] !== reference.identifier
  ) {
    return false;
  }
  return isNumberCheck(parent.callee);
}

function literalNumber(node: TSESTree.Node): number | undefined {
  return node.type === AST_NODE_TYPES.Literal && typeof node.value === 'number'
    ? node.value
    : undefined;
}

function excludesZero(reference: TSESLint.Scope.Reference): boolean {
  const { identifier } = reference;
  const { parent } = identifier;
  if (parent.type !== AST_NODE_TYPES.BinaryExpression) {
    return false;
  }
  const onLeft = parent.left === identifier;
  const bound = literalNumber(onLeft ? parent.right : parent.left);
  const operator = onLeft ? parent.operator : FLIPPED[parent.operator];
  return bound !== undefined && ZERO_EXCLUDING_BOUNDS[String(operator)] === bound;
}

export function numberChecks(
  sourceCode: SourceCode,
  coercion: TSESTree.Node,
): { readonly checked: boolean; readonly bounded: boolean } {
  const { parent } = coercion;
  if (parent?.type === AST_NODE_TYPES.CallExpression && parent.arguments[0] === coercion) {
    return { checked: isNumberCheck(parent.callee), bounded: false };
  }
  if (parent?.type !== AST_NODE_TYPES.VariableDeclarator || parent.init !== coercion) {
    return { checked: false, bounded: false };
  }
  const references = sourceCode
    .getDeclaredVariables(parent)
    .flatMap((variable) => variable.references)
    .filter((reference) => reference.identifier !== parent.id);
  return { checked: references.some(checkedBy), bounded: references.some(excludesZero) };
}

function isSplitCall(node: TSESTree.Expression | undefined): boolean {
  return (
    node?.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    nameOf(node.callee.property) === 'split'
  );
}

function isSplitElement(sourceCode: SourceCode, identifier: TSESTree.Identifier): boolean {
  const declarator = variableNamed(sourceCode, identifier)?.defs.at(0)?.node;
  return (
    declarator?.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.id.type === AST_NODE_TYPES.ArrayPattern &&
    isSplitCall(declarator.init ?? undefined)
  );
}

export function isSplitPart(sourceCode: SourceCode, value: TSESTree.Node): boolean {
  return [...depthFirst<TSESTree.Node>(value, syntaxChildren)].some(
    (node) => node.type === AST_NODE_TYPES.Identifier && isSplitElement(sourceCode, node),
  );
}
