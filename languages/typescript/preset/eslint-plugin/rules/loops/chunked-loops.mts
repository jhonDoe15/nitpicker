import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../security/security-values.mts';
import { hasArrayType, hasOnlyTypeFlags } from '../support/checked-types.mts';
import { ts } from '../typed/typescript-views.mts';
import { findVariable } from '../analysis/constant-resolution.mts';
import { isNode, nameOf } from '../typed/node-views.mts';
import { contains } from '../analysis/ancestry/ancestry.mts';
import { calleeName, isFunction, TYPE_WRAPPERS, unwrapOf } from '../typed/syntax-views.mts';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { holdsParts, makesParts } from './parts/part-lists.mts';
import { isPartSlice } from './parts/part-slices.mts';
import { isHeldPart } from './parts/indexed/held-parts.mts';
import { withMadeParts } from './parts/indexed/made-parts.mts';
import { isMadeFrom, isText, isWholePart } from './parts/part-values.mts';
import { passNodes } from './bounded/pass-changes.mts';
import { inputsSoFar, type Call } from './builders/chain-execution.mts';
import { intoFunctions } from './repeats/polling-loops.mts';
import { descendants, type EnclosingLoop } from './shapes/loop-shapes.mts';

const PLAIN_VALUES = ts.TypeFlags.StringLike | ts.TypeFlags.NumberLike;
const LODASH = new Set<string | undefined>(['_', 'lodash']);
const LODASH_WALKS = new Set<string | undefined>(['map', 'forEach']);

type FunctionNode =
  TSESTree.FunctionDeclaration | TSESTree.FunctionExpression | TSESTree.ArrowFunctionExpression;

function declaredIn(context: Context, node: TSESTree.Node): readonly TSESLint.Scope.Variable[] {
  return context.sourceCode.getDeclaredVariables(node);
}

function isTypedChunk(context: Context, node: TSESTree.Node | undefined): boolean {
  return node?.type === AST_NODE_TYPES.Identifier && hasArrayType(context, node, false) === 'yes';
}

function entriesList(node: TSESTree.Node): TSESTree.Node | undefined {
  const callee = node.type === AST_NODE_TYPES.CallExpression ? node.callee : undefined;
  return callee?.type === AST_NODE_TYPES.MemberExpression && calleeName(callee) === 'entries'
    ? callee.object
    : undefined;
}

function entryPart(
  context: Context,
  { right }: TSESTree.ForOfStatement,
  item: TSESTree.Node,
): TSESTree.Node | undefined {
  const list = entriesList(right);
  const part = item.type === AST_NODE_TYPES.ArrayPattern ? item.elements[1] : undefined;
  if (!(list && part && holdsParts(list, context))) {
    return undefined;
  }
  return hasOnlyTypeFlags(context, part, PLAIN_VALUES) ? undefined : part;
}

function loopVariables(
  context: Context,
  left: TSESTree.ForOfStatement['left'],
): readonly TSESLint.Scope.Variable[] {
  if (left.type === AST_NODE_TYPES.VariableDeclaration) {
    return declaredIn(context, left);
  }
  const variable =
    left.type === AST_NODE_TYPES.Identifier ? findVariable(context, left, left.name) : undefined;
  return variable === undefined ? [] : [variable];
}

function forOfChunks(
  context: Context,
  loop: TSESTree.ForOfStatement,
): readonly TSESLint.Scope.Variable[] {
  const { left, right } = loop;
  const item = left.type === AST_NODE_TYPES.VariableDeclaration ? left.declarations[0].id : left;
  const entry = entryPart(context, loop, item);
  if (entry !== undefined) {
    return declaredIn(context, left).filter((variable) =>
      variable.defs.some((def) => contains(entry, def.name)),
    );
  }
  if (!((holdsParts(right, context) && !isText(context, item)) || isTypedChunk(context, item))) {
    return [];
  }
  return loopVariables(context, left);
}

function iteratedBy(callback: FunctionNode): TSESTree.Node[] {
  const callee = fieldOf(callback.parent, 'callee');
  const object = fieldOf(callee, 'object');
  const method = nameOf(fieldOf(callee, 'property'));
  const owner = nameOf(object);
  const takesList =
    (method === 'from' && owner === 'Array') || (LODASH_WALKS.has(method) && LODASH.has(owner));
  const iterated = takesList ? fieldOf(fieldOf(callback.parent, 'arguments'), '0') : object;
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
  if (isHeldPart(unwrapOf(init, TYPE_WRAPPERS), found, context)) {
    return true;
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

function cutsPart(node: TSESTree.Node, found: EnclosingLoop, context: Context): boolean {
  return (
    isPartSlice(node, found, context) ||
    (isHeldPart(node, found, context) && isWholePart(node, context))
  );
}

function takesVariable(
  inputs: readonly TSESTree.Node[],
  parts: readonly TSESLint.Scope.Variable[],
  context: Context,
): boolean {
  return parts.some((variable) =>
    variable.references.some(
      ({ identifier }) =>
        isWholePart(identifier, context) && inputs.some((input) => contains(input, identifier)),
    ),
  );
}

function makesPartInline(
  inputs: readonly TSESTree.Node[],
  found: EnclosingLoop,
  context: Context,
): boolean {
  return inputs
    .flatMap((input) => descendants(input, context.sourceCode.visitorKeys, intoFunctions))
    .some((node) => makesParts(node) || cutsPart(node, found, context));
}

function queriesPart(
  query: Call,
  parts: readonly TSESLint.Scope.Variable[],
  { found, context }: { readonly found: EnclosingLoop; readonly context: Context },
): boolean {
  const inputs = inputsSoFar(query);
  return (
    takesVariable(inputs, parts, context) ||
    inputs
      .flatMap((input) => descendants(input, context.sourceCode.visitorKeys, intoFunctions))
      .some((node) => cutsPart(node, found, context))
  );
}

export function passesChunk(call: Call, found: EnclosingLoop, context: Context): boolean {
  const inputs = inputsSoFar(call);
  if (makesPartInline(inputs, found, context)) {
    return true;
  }
  const pass = { found, context };
  const parts = withMadeParts(partVariables(context, found), {
    ...pass,
    takesPart: (query, known) => queriesPart(query, known, pass),
  });
  return takesVariable(inputs, parts, context);
}
