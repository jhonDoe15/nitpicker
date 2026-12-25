import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
  isFunctionNode,
  soleDefinition,
  stringValue,
} from '../../analysis/constant-resolution.mts';
import { annotationOf, functionAt } from '../../analysis/imported/source-modules.mts';
import { memberName, type Context } from '../../security/security-values.mts';
import { ancestorsOf, contains, nameOf } from '../../typed/node-views.mts';
import { wordsOf as untypedWordsOf } from '../../../../../../../shared/naming/secret-words.mts';
import { skipped } from '../io-origin.mts';
import {
  calledName,
  CHUNKERS,
  explicitSize,
  numeric,
  resolvedValue,
} from './fixed-collections.mts';

type Part = { readonly parts: TSESTree.Node; readonly loop: TSESTree.Node };

const wordsOf: (name: string) => string[] = untypedWordsOf;
const { DefinitionType } = TSESLint.Scope;
const PART_WORDS = new Set(['chunk', 'chunks', 'chunked', 'batch', 'batches']);
const JOINING_WORDS = new Set(['merge', 'join', 'concat', 'combine', 'flatten', 'unchunk']);
const TAKES_ONE = new Set(['shift', 'pop']);
const NO_SIZES = new Set<string>([
  AST_NODE_TYPES.ArrayExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.NewExpression,
  AST_NODE_TYPES.TemplateLiteral,
]);
const OTHER_TYPES = new Set<string>([
  AST_NODE_TYPES.TSArrayType,
  AST_NODE_TYPES.TSBooleanKeyword,
  AST_NODE_TYPES.TSNullKeyword,
  AST_NODE_TYPES.TSStringKeyword,
  AST_NODE_TYPES.TSTemplateLiteralType,
  AST_NODE_TYPES.TSTupleType,
  AST_NODE_TYPES.TSTypeOperator,
  AST_NODE_TYPES.TSUndefinedKeyword,
]);
const OTHER_NAMES = new Set<string | undefined>(['Array', 'Date', 'Map', 'ReadonlyArray', 'Set']);
const LOOPS = new Set<string>([
  AST_NODE_TYPES.ForStatement,
  AST_NODE_TYPES.ForOfStatement,
  AST_NODE_TYPES.ForInStatement,
  AST_NODE_TYPES.WhileStatement,
  AST_NODE_TYPES.DoWhileStatement,
]);

export function enclosingLoopStatement(node: TSESTree.Node): TSESTree.Node | undefined {
  const found = ancestorsOf(node).find(({ type }) => LOOPS.has(type) || type.includes('Function'));
  return found !== undefined && LOOPS.has(found.type) ? found : undefined;
}

function isPartName(name: string): boolean {
  const words = wordsOf(name);
  return (
    CHUNKERS.has(name) ||
    (words.some((word) => PART_WORDS.has(word)) && !words.some((word) => JOINING_WORDS.has(word)))
  );
}

function holdsNoSize(type: TSESTree.TypeNode): boolean {
  if (type.type === AST_NODE_TYPES.TSLiteralType) {
    return stringValue(type.literal) !== undefined;
  }
  return type.type === AST_NODE_TYPES.TSTypeReference
    ? OTHER_NAMES.has(nameOf(type.typeName))
    : OTHER_TYPES.has(type.type);
}

function isOtherType(type: TSESTree.TypeNode | undefined): boolean {
  return type?.type === AST_NODE_TYPES.TSUnionType
    ? type.types.every(holdsNoSize)
    : type !== undefined && holdsNoSize(type);
}

function isStatedOtherwise(context: Context, node: TSESTree.Node): boolean {
  const name =
    node.type === AST_NODE_TYPES.Identifier ? soleDefinition(context, node)?.name : undefined;
  return isOtherType(name && annotationOf(name));
}

function takesSize(context: Context, call: TSESTree.CallExpression, index: number): boolean {
  const helper = functionAt(context, call.callee)?.node;
  const parameter =
    isFunctionNode(helper) || helper?.type === AST_NODE_TYPES.TSDeclareFunction
      ? helper.params[index]
      : undefined;
  return !isOtherType(parameter && annotationOf(parameter));
}

function holdsNumber(context: Context, { properties }: TSESTree.ObjectExpression): boolean {
  return properties.some(
    (property) => property.type === AST_NODE_TYPES.Property && numeric(context, property.value),
  );
}

function canBeSize(context: Context, value: TSESTree.Node): boolean {
  if (value.type === AST_NODE_TYPES.Literal) {
    return typeof value.value === 'number';
  }
  return value.type === AST_NODE_TYPES.ObjectExpression
    ? holdsNumber(context, value)
    : !(NO_SIZES.has(value.type) || isStatedOtherwise(context, value));
}

function isSize(context: Context, node: TSESTree.Node): boolean {
  const value = resolvedValue(context, node);
  return (
    value !== undefined &&
    canBeSize(context, value) &&
    !isStatedOtherwise(context, skipped(node)) &&
    explicitSize(value)
  );
}

function getsSize(context: Context, call: TSESTree.CallExpression): boolean {
  const [first, ...others] = call.arguments;
  if (others.length > 0) {
    return others.some(
      (argument, index) => isSize(context, argument) && takesSize(context, call, index + 1),
    );
  }
  return (
    first !== undefined &&
    call.callee.type === AST_NODE_TYPES.MemberExpression &&
    numeric(context, first)
  );
}

function makesParts(context: Context, node: TSESTree.Node): boolean {
  const target = resolvedValue(context, node);
  return (
    target?.type === AST_NODE_TYPES.CallExpression &&
    isPartName(calledName(target) ?? '') &&
    getsSize(context, target)
  );
}

function entriesOwner(node: TSESTree.Node): TSESTree.Node | undefined {
  const target = skipped(node);
  return target.type === AST_NODE_TYPES.CallExpression &&
    target.callee.type === AST_NODE_TYPES.MemberExpression &&
    memberName(target.callee) === 'entries'
    ? target.callee.object
    : undefined;
}

function readList(
  { id }: TSESTree.VariableDeclarator,
  name: TSESTree.Node,
  list: TSESTree.Node,
): TSESTree.Node | undefined {
  if (id.type === AST_NODE_TYPES.Identifier) {
    return list;
  }
  const isValue = id.type === AST_NODE_TYPES.ArrayPattern && id.elements[1] === name;
  return isValue ? entriesOwner(list) : undefined;
}

function loopPart(context: Context, identifier: TSESTree.Identifier): Part | undefined {
  const definition = findVariable(context, identifier, identifier.name)?.defs[0];
  if (definition?.type !== DefinitionType.Variable) {
    return undefined;
  }
  const { parent } = definition.node;
  const loop = parent.parent;
  if (loop.type !== AST_NODE_TYPES.ForOfStatement || loop.left !== parent) {
    return undefined;
  }
  const parts = readList(definition.node, definition.name, loop.right);
  return parts && { parts, loop };
}

function partSource(target: TSESTree.Node): TSESTree.Node | undefined {
  if (target.type === AST_NODE_TYPES.MemberExpression) {
    return target.computed && memberName(target) === undefined ? target.object : undefined;
  }
  return target.type === AST_NODE_TYPES.CallExpression &&
    target.callee.type === AST_NODE_TYPES.MemberExpression &&
    TAKES_ONE.has(memberName(target.callee) ?? '')
    ? target.callee.object
    : undefined;
}

function readPart(target: TSESTree.Node): Part | undefined {
  const parts = partSource(target);
  const loop = parts && enclosingLoopStatement(target);
  return parts === undefined || loop === undefined ? undefined : { parts, loop };
}

export function isPartOfList(context: Context, target: TSESTree.Node, at: TSESTree.Node): boolean {
  const part =
    target.type === AST_NODE_TYPES.Identifier ? loopPart(context, target) : readPart(target);
  return part !== undefined && contains(part.loop, at) && makesParts(context, part.parts);
}
