import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { isFunctionNode } from '../constant-resolution.mts';
import { buildsArray } from '../static-shapes.mts';
import {
  depthFirst,
  isIdentifierNamed,
  nameOf,
  nodeChildren,
  nodesWithoutNested,
  type FileContext,
} from '../../typed/node-views.mts';
import type { FunctionNode } from '../../typed/syntax-views.mts';
import { EMPTY_TYPES, LIST_TYPE_NAMES } from './declared-types.mts';
import { constantValue, declarationAt, type Place } from './source-modules.mts';

type Candidate = Place & { readonly awaited: boolean };
type Shape = 'array' | 'other' | readonly Candidate[];

type Wrapper =
  | TSESTree.ChainExpression
  | TSESTree.TSAsExpression
  | TSESTree.TSNonNullExpression
  | TSESTree.TSSatisfiesExpression
  | TSESTree.TSTypeAssertion;

const { DefinitionType } = TSESLint.Scope;
const ARRAY = 'array';
const OTHER = 'other';
const MAX_CANDIDATES = 200;
const WRAPPERS = new Set<string>([
  'ChainExpression',
  'TSAsExpression',
  'TSNonNullExpression',
  'TSSatisfiesExpression',
  'TSTypeAssertion',
]);
const FUNCTIONS = new Set<string>([
  'ArrowFunctionExpression',
  'FunctionDeclaration',
  'FunctionExpression',
]);

function isWrapper(node: TSESTree.Node): node is Wrapper {
  return WRAPPERS.has(node.type);
}

function shapeOfAll(candidate: Candidate, nodes: readonly TSESTree.Node[]): Shape {
  return nodes.length === 0 ? OTHER : nodes.map((node) => ({ ...candidate, node }));
}

function wrappedType(candidate: Candidate, type: TSESTree.TSTypeReference) {
  const name = nameOf(type.typeName);
  const isWrapped = name === 'Readonly' || (name === 'Promise' && candidate.awaited);
  return isWrapped ? type.typeArguments?.params[0] : undefined;
}

function referenceShape(candidate: Candidate, type: TSESTree.TSTypeReference): Shape {
  const wrapped = wrappedType(candidate, type);
  if (wrapped !== undefined) {
    return [{ ...candidate, node: wrapped }];
  }
  if (LIST_TYPE_NAMES.has(nameOf(type.typeName))) {
    return ARRAY;
  }
  const alias = declarationAt(candidate.module, type.typeName);
  return alias?.definition.node.type === AST_NODE_TYPES.TSTypeAliasDeclaration
    ? [{ ...candidate, module: alias.module, node: alias.definition.node.typeAnnotation }]
    : OTHER;
}

function typeShape(candidate: Candidate): Shape | undefined {
  const { node } = candidate;
  if (node.type === AST_NODE_TYPES.TSArrayType || node.type === AST_NODE_TYPES.TSTupleType) {
    return ARRAY;
  }
  if (node.type === AST_NODE_TYPES.TSTypeOperator) {
    return node.operator === 'readonly' && node.typeAnnotation !== undefined
      ? [{ ...candidate, node: node.typeAnnotation }]
      : OTHER;
  }
  if (node.type === AST_NODE_TYPES.TSUnionType) {
    return shapeOfAll(
      candidate,
      node.types.filter((member) => !EMPTY_TYPES.has(member.type)),
    );
  }
  return node.type === AST_NODE_TYPES.TSTypeReference ? referenceShape(candidate, node) : undefined;
}

function splitsText(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.MemberExpression && isIdentifierNamed(node.property, 'split');
}

function returnedShape(candidate: Candidate, called: FunctionNode): Shape {
  const splits = [...depthFirst<TSESTree.Node>(called.body, nodeChildren)].some(splitsText);
  if (splits || called.generator) {
    return OTHER;
  }
  if (called.returnType !== undefined) {
    return [{ ...candidate, node: called.returnType.typeAnnotation }];
  }
  if (called.async && !candidate.awaited) {
    return OTHER;
  }
  if (called.body.type !== AST_NODE_TYPES.BlockStatement) {
    return [{ ...candidate, node: called.body }];
  }
  const returned = nodesWithoutNested(called.body, FUNCTIONS, nodeChildren)
    .filter((node) => node.type === AST_NODE_TYPES.ReturnStatement)
    .map(({ argument }) => argument);
  const values = returned.filter((value) => value !== null);
  return values.length < returned.length ? OTHER : shapeOfAll(candidate, values);
}

function callShape(candidate: Candidate, call: TSESTree.CallExpression): Shape {
  if (buildsArray(candidate.module, call)) {
    return ARRAY;
  }
  const declaration = declarationAt(candidate.module, call.callee);
  const called =
    declaration?.definition.type === DefinitionType.FunctionName
      ? declaration.definition.node
      : declaration && constantValue(declaration);
  return declaration !== undefined && isFunctionNode(called)
    ? returnedShape({ ...candidate, module: declaration.module }, called)
    : OTHER;
}

function nameShape(candidate: Candidate, identifier: TSESTree.Identifier): Shape {
  const declaration = declarationAt(candidate.module, identifier);
  const name = declaration?.definition.name;
  if (declaration === undefined || name?.type !== AST_NODE_TYPES.Identifier) {
    return OTHER;
  }
  const value = name.typeAnnotation?.typeAnnotation ?? constantValue(declaration);
  return value === undefined ? OTHER : [{ ...candidate, module: declaration.module, node: value }];
}

function valueShape(candidate: Candidate): Shape {
  const { node } = candidate;
  if (node.type === AST_NODE_TYPES.ArrayExpression) {
    return ARRAY;
  }
  if (node.type === AST_NODE_TYPES.Identifier) {
    return nameShape(candidate, node);
  }
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return callShape(candidate, node);
  }
  if (node.type === AST_NODE_TYPES.AwaitExpression) {
    return [{ ...candidate, node: node.argument, awaited: true }];
  }
  if (node.type === AST_NODE_TYPES.ConditionalExpression) {
    return shapeOfAll(candidate, [node.consequent, node.alternate]);
  }
  return isWrapper(node) ? [{ ...candidate, node: node.expression }] : OTHER;
}

export function isDeclaredArray(module: FileContext, node: TSESTree.Node | undefined): boolean {
  const pending: Candidate[] = node === undefined ? [] : [{ module, node, awaited: false }];
  const seen = new Set<TSESTree.Node>();
  let found = false;
  for (const candidate of pending) {
    if (seen.has(candidate.node)) {
      continue;
    }
    seen.add(candidate.node);
    const shape = typeShape(candidate) ?? valueShape(candidate);
    if (shape === OTHER || seen.size > MAX_CANDIDATES) {
      return false;
    }
    if (shape === ARRAY) {
      found = true;
    } else {
      appendAll(pending, shape);
    }
  }
  return found;
}
