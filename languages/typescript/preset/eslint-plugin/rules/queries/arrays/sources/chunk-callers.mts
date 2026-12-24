import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  isFunctionNode,
  referencesOf,
  soleDefinition,
} from '../../../analysis/constant-resolution.mts';

import { unwrapped, type Context } from '../../../security/security-values.mts';
import { functionBinding, type FunctionNode } from '../../../typed/node-views.mts';
import { isExport } from '../../../typed/syntax-views.mts';
import { outerOf } from '../../result-uses.mts';
import { chunkedCallback, isChunkLoop, isLimitedLoader } from './chunks.mts';
import { isFixedList } from './fixed-lists.mts';

type Parameter = { readonly fn: FunctionNode; readonly index: number };

const { DefinitionType } = TSESLint.Scope;

function isExportedName(name: TSESTree.Identifier): boolean {
  const { parent } = name;
  const statement =
    parent.type === AST_NODE_TYPES.VariableDeclarator ? parent.parent.parent : parent.parent;
  return statement !== undefined && isExport(statement);
}

function parameterOf(context: Context, name: TSESTree.Identifier): Parameter | undefined {
  const definition = soleDefinition(context, name);
  const fn = definition?.type === DefinitionType.Parameter ? definition.node : undefined;
  return isFunctionNode(fn)
    ? { fn, index: fn.params.findIndex((param) => param === definition?.name) }
    : undefined;
}

function isChunkName(context: Context, name: TSESTree.Identifier): boolean {
  const parameter = parameterOf(context, name);
  if (parameter !== undefined) {
    return parameter.index === 0 && chunkedCallback(context, parameter.fn);
  }
  const definition = soleDefinition(context, name);
  const loop = definition?.type === DefinitionType.Variable ? definition.parent.parent : undefined;
  return isChunkLoop(context, loop);
}

function isChunkPart(context: Context, argument: TSESTree.Node | undefined): boolean {
  const target = unwrapped(argument);
  return (
    target !== undefined &&
    (isFixedList(context, target) ||
      (target.type === AST_NODE_TYPES.Identifier && isChunkName(context, target)))
  );
}

function passesChunk(context: Context, use: TSESTree.Node, index: number): boolean {
  const callee = outerOf(use);
  if (isLimitedLoader(context, callee)) {
    return index === 0;
  }
  const call = callee.parent;
  if (call?.type !== AST_NODE_TYPES.CallExpression || call.callee !== callee) {
    return false;
  }
  const given = call.arguments.slice(0, index + 1);
  return (
    given.every((argument) => argument.type !== AST_NODE_TYPES.SpreadElement) &&
    isChunkPart(context, given[index])
  );
}

/** Whether every call of the function that has `name` as a parameter passes one chunk of a list. */
export function onlyGetsChunks(context: Context, name: TSESTree.Identifier): boolean {
  const parameter = parameterOf(context, name);
  if (parameter === undefined || parameter.index === -1) {
    return false;
  }
  const binding = functionBinding(parameter.fn);
  if (binding === undefined || isExportedName(binding)) {
    return false;
  }
  const uses = referencesOf(context, binding, binding.name).filter(({ init }) => init !== true);
  return (
    uses.length > 0 &&
    uses.every(({ identifier }) => passesChunk(context, identifier, parameter.index))
  );
}
