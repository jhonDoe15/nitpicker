import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { chainEnd } from '../../../../../../../shared/traversal.mts';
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
import { isConstAssertion, memberStep, propertyValue } from './member-steps.mts';
import { declarationAt, functionAt, valueAt, type Place } from './source-modules.mts';

type Candidate = Place & { readonly awaited: boolean };
type Shape = 'array' | 'other' | readonly Candidate[];

type Wrapper =
  | TSESTree.ChainExpression
  | TSESTree.TSAsExpression
  | TSESTree.TSNonNullExpression
  | TSESTree.TSSatisfiesExpression
  | TSESTree.TSTypeAssertion;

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
  const alias = declarationAt(candidate.module, type.typeName, 'type');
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
  const called = functionAt(candidate.module, call.callee);
  return called !== undefined && isFunctionNode(called.node)
    ? returnedShape({ ...candidate, module: called.module }, called.node)
    : OTHER;
}

function literalOf(node: TSESTree.Node): TSESTree.Node {
  return chainEnd<TSESTree.Node>(node, (current) =>
    current.type === AST_NODE_TYPES.TSSatisfiesExpression ||
    (current.type === AST_NODE_TYPES.TSAsExpression && isConstAssertion(current))
      ? current.expression
      : undefined,
  );
}

function memberShape(candidate: Candidate, member: TSESTree.MemberExpression): Shape {
  const holder = valueAt(candidate.module, member.object);
  const node = holder && propertyValue(literalOf(holder.node), memberStep(member));
  return holder === undefined || node === undefined
    ? OTHER
    : [{ ...candidate, module: holder.module, node }];
}

function namedShape(
  candidate: Candidate,
  name: TSESTree.Identifier | TSESTree.MemberExpression,
): Shape {
  const place = valueAt(candidate.module, name);
  if (place !== undefined) {
    return [{ ...candidate, module: place.module, node: place.node }];
  }
  return name.type === AST_NODE_TYPES.MemberExpression ? memberShape(candidate, name) : OTHER;
}

function valueShape(candidate: Candidate): Shape {
  const { node } = candidate;
  if (node.type === AST_NODE_TYPES.ArrayExpression) {
    return ARRAY;
  }
  if (node.type === AST_NODE_TYPES.Identifier || node.type === AST_NODE_TYPES.MemberExpression) {
    return namedShape(candidate, node);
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
