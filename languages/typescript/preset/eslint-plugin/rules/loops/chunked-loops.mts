import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../security/security-values.mts';
import { hasArrayType } from '../support/checked-types.mts';
import { findVariable } from '../analysis/constant-resolution.mts';
import { contains, isNode, nameOf } from '../typed/node-views.mts';
import { isFunction } from '../typed/syntax-views.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { holdsParts, makesParts } from './parts/part-lists.mts';
import { isPartSlice } from './parts/part-slices.mts';
import { isMadeFrom, isText, isWholePart, withMadeValues } from './parts/part-values.mts';
import { passNodes } from './bounded/pass-changes.mts';
import { inputsSoFar, type Call } from './builders/chain-execution.mts';
import { intoFunctions } from './repeats/polling-loops.mts';
import { descendants, type EnclosingLoop } from './shapes/loop-shapes.mts';

type FunctionNode =
  TSESTree.FunctionDeclaration | TSESTree.FunctionExpression | TSESTree.ArrowFunctionExpression;

function declaredIn(context: Context, node: TSESTree.Node): readonly TSESLint.Scope.Variable[] {
  return context.sourceCode.getDeclaredVariables(node);
}

function isTypedChunk(context: Context, node: TSESTree.Node | undefined): boolean {
  return node?.type === AST_NODE_TYPES.Identifier && hasArrayType(context, node, false) === 'yes';
}

function forOfChunks(
  context: Context,
  loop: TSESTree.ForOfStatement,
): readonly TSESLint.Scope.Variable[] {
  const { left, right } = loop;
  const item = left.type === AST_NODE_TYPES.VariableDeclaration ? left.declarations[0].id : left;
  if (!((holdsParts(right, context) && !isText(context, item)) || isTypedChunk(context, item))) {
    return [];
  }
  if (left.type === AST_NODE_TYPES.VariableDeclaration) {
    return declaredIn(context, left);
  }
  const variable =
    left.type === AST_NODE_TYPES.Identifier ? findVariable(context, left, left.name) : undefined;
  return variable === undefined ? [] : [variable];
}

function iteratedBy(callback: FunctionNode): TSESTree.Node[] {
  const callee = fieldOf(callback.parent, 'callee');
  const object = fieldOf(callee, 'object');
  const mapsFrom = nameOf(fieldOf(callee, 'property')) === 'from' && nameOf(object) === 'Array';
  const iterated = mapsFrom ? fieldOf(fieldOf(callback.parent, 'arguments'), '0') : object;
  return [iterated].filter(isNode);
}

function callbackChunks(
  context: Context,
  callback: FunctionNode,
): readonly TSESLint.Scope.Variable[] {
  const [param] = callback.params;
  const isChunk =
    param !== undefined &&
    ((iteratedBy(callback).some((iterated) => holdsParts(iterated, context)) &&
      !isText(context, param)) ||
      isTypedChunk(context, param));
  return isChunk
    ? declaredIn(context, callback).filter((variable) =>
        variable.defs.some((def) => contains(param, def.name)),
      )
    : [];
}

function holdsSlice(
  { init, id }: TSESTree.VariableDeclarator,
  found: EnclosingLoop,
  context: Context,
): boolean {
  if (init === null) {
    return false;
  }
  if (id.type !== AST_NODE_TYPES.Identifier) {
    return isPartSlice(init, found, context);
  }
  return descendants(init, context.sourceCode.visitorKeys, isFunction).some(
    (node) => isMadeFrom(init, node, context) && isPartSlice(node, found, context),
  );
}

function slicedParts(context: Context, found: EnclosingLoop): readonly TSESLint.Scope.Variable[] {
  return passNodes(found, context.sourceCode.visitorKeys)
    .filter((node) => node.type === AST_NODE_TYPES.VariableDeclarator)
    .filter((declarator) => holdsSlice(declarator, found, context))
    .flatMap((declarator) => declaredIn(context, declarator));
}

function partVariables(context: Context, found: EnclosingLoop): readonly TSESLint.Scope.Variable[] {
  if (found.callback !== undefined) {
    return [...callbackChunks(context, found.callback), ...slicedParts(context, found)];
  }
  const iterated =
    found.loop.type === AST_NODE_TYPES.ForOfStatement ? forOfChunks(context, found.loop) : [];
  return [...iterated, ...slicedParts(context, found)];
}

function makesPartInline(
  inputs: readonly TSESTree.Node[],
  found: EnclosingLoop,
  context: Context,
): boolean {
  return inputs
    .flatMap((input) => descendants(input, context.sourceCode.visitorKeys, intoFunctions))
    .some((node) => makesParts(node) || isPartSlice(node, found, context));
}

export function passesChunk(call: Call, found: EnclosingLoop, context: Context): boolean {
  const inputs = inputsSoFar(call);
  if (makesPartInline(inputs, found, context)) {
    return true;
  }
  return withMadeValues(partVariables(context, found), found, context).some((variable) =>
    variable.references.some(
      ({ identifier }) =>
        isWholePart(identifier, context) && inputs.some((input) => contains(input, identifier)),
    ),
  );
}
