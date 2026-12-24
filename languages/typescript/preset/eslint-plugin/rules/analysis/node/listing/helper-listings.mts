import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { returnedValues } from '../../../async/operations/race-operations.mts';
import { findVariable, isFunctionNode, resolveFunction } from '../../constant-resolution.mts';
import { nameOf } from '../../../typed/node-views.mts';
import { unwrapOf } from '../../../typed/syntax-views.mts';
import type { ListingScope } from '../listed-entry-sources.mts';

export type DirectoryOf = (listing: TSESTree.Node) => TSESTree.Node | undefined;
type Follow = (listing: TSESTree.Node, inHelper: DirectoryOf) => TSESTree.Node | undefined;

const MAX_HELPERS = 3;

const WRAPPER_KINDS = [
  AST_NODE_TYPES.AwaitExpression,
  AST_NODE_TYPES.TSAsExpression,
  AST_NODE_TYPES.TSNonNullExpression,
  AST_NODE_TYPES.TSSatisfiesExpression,
  AST_NODE_TYPES.ChainExpression,
];

export function inner(expression: TSESTree.Node): TSESTree.Node {
  return unwrapOf(expression, WRAPPER_KINDS);
}

export function isEmptyArray(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.ArrayExpression && node.elements.length === 0;
}

function isWritten(scope: ListingScope, name: TSESTree.Identifier): boolean {
  return (
    findVariable(scope, name, name.name)?.references.some((reference) => reference.isWrite()) ??
    true
  );
}

function parameterIndex(
  scope: ListingScope,
  parameters: readonly TSESTree.Node[],
  directory: TSESTree.Node | undefined,
): number {
  if (
    directory?.type !== AST_NODE_TYPES.Identifier ||
    nameOf(parameters[0]) === 'this' ||
    isWritten(scope, directory)
  ) {
    return -1;
  }
  const declared = findVariable(scope, directory, directory.name)?.defs[0]?.name;
  return parameters.findIndex((parameter) => parameter === declared);
}

export function helperDirectory(
  scope: ListingScope,
  call: TSESTree.CallExpression,
  directoryOf: DirectoryOf,
): TSESTree.Node | undefined {
  const { callee } = call;
  const helper = resolveFunction(scope, callee);
  if (
    callee.type !== AST_NODE_TYPES.Identifier ||
    !isFunctionNode(helper) ||
    helper.generator ||
    (helper.type === AST_NODE_TYPES.FunctionDeclaration && isWritten(scope, callee))
  ) {
    return undefined;
  }
  const indexes = new Set(
    returnedValues(helper)
      .filter((value) => !isEmptyArray(value))
      .map((value) => parameterIndex(scope, helper.params, directoryOf(value))),
  );
  const [index = -1] = indexes;
  const given = call.arguments.slice(0, index + 1);
  return indexes.size === 1 &&
    given.every((argument) => argument.type !== AST_NODE_TYPES.SpreadElement)
    ? given[index]
    : undefined;
}

export function throughHelpers(follow: Follow): DirectoryOf {
  const levels = Array.from({ length: MAX_HELPERS + 1 });
  return levels.reduce<DirectoryOf>(
    (inHelper) => (listing) => follow(listing, inHelper),
    () => undefined,
  );
}
