import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { returnedValues } from '../../../async/operations/race-operations.mts';
import { findVariable, isFunctionNode, resolveFunction } from '../../constant-resolution.mts';
import type { ListingScope } from '../listed-entry-sources.mts';

type DirectoryOf = (listing: TSESTree.Node) => TSESTree.Node | undefined;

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
  if (directory?.type !== AST_NODE_TYPES.Identifier || isWritten(scope, directory)) {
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
