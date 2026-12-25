import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { findVariable } from '../analysis/constant-resolution.mts';
import { enclosingLoop } from '../loops/shapes/loop-shapes.mts';
import { hasArrayType } from '../support/checked-types.mts';
import { nameOf } from '../typed/node-views.mts';
import { contains } from '../analysis/ancestry/ancestry.mts';
import { concatReduceFix } from '../../fixes/collections/reduce/concat-reduce-fix.mts';
import { loopConcatFix } from '../../fixes/collections/loops/loop-concat-fix.mts';
import { fixable, suggestible } from '../../fixes/support/descriptors.mts';
import { accumulatorCopy } from './accumulator-copies.mts';
import { collectionCopy, joinedBytes, propertyConcat } from './growing-copies/copy-sites.mts';
import { iteratesFixedList, onlyFixedRepeats } from './costly-forms/scans/fixed-repeats.mts';

type FunctionNode = TSESTree.ArrowFunctionExpression | TSESTree.FunctionExpression;
type MessageId = 'concat' | 'copy' | 'joinBytes' | 'loopConcat' | 'loopCopy' | 'pushOntoArray';
type Docs = { readonly requiresTypeChecking: boolean };
type Context = Readonly<TSESLint.RuleContext<MessageId, []>>;
type Reducer = { readonly node: FunctionNode; readonly start: TSESTree.Node | undefined };
type LoopSite = {
  readonly loop?: TSESTree.Node | undefined;
  readonly callback?: TSESTree.Node | undefined;
};

const { DefinitionType } = TSESLint.Scope;

const REDUCERS = new Set(['reduce', 'reduceRight']);
function isFunction(node: TSESTree.Node | undefined): node is FunctionNode {
  return (
    node?.type === AST_NODE_TYPES.ArrowFunctionExpression ||
    node?.type === AST_NODE_TYPES.FunctionExpression
  );
}

function reducerOf(call: TSESTree.CallExpression): Reducer | undefined {
  const [callback, start] = call.arguments;
  const method =
    call.callee.type === AST_NODE_TYPES.MemberExpression ? nameOf(call.callee.property) : undefined;
  const isReduce = method !== undefined && REDUCERS.has(method);
  return isReduce && isFunction(callback) && callback.params[0]?.type === AST_NODE_TYPES.Identifier
    ? { node: callback, start }
    : undefined;
}

function isConcatOf(value: TSESTree.Node, name: string): boolean {
  const callee = value.type === AST_NODE_TYPES.CallExpression ? value.callee : undefined;
  return (
    callee?.type === AST_NODE_TYPES.MemberExpression &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    callee.object.name === name &&
    nameOf(callee.property) === 'concat'
  );
}

function isArrayValue(
  context: Context,
  node: TSESTree.Node,
  start: TSESTree.Node | undefined,
): boolean {
  const typed = hasArrayType(context, node);
  return typed === 'unknown' ? start?.type === AST_NODE_TYPES.ArrayExpression : typed === 'yes';
}

function outsideDefinition(
  context: Context,
  target: TSESTree.Identifier,
  found: LoopSite,
): TSESLint.Scope.Definition | undefined {
  const scope = found.loop ?? found.callback;
  const definition = findVariable(context, target, target.name)?.defs[0];
  return scope !== undefined && definition !== undefined && !contains(scope, definition.name)
    ? definition
    : undefined;
}

function selfConcatTarget(node: TSESTree.AssignmentExpression): TSESTree.Identifier | undefined {
  const { left, right, operator } = node;
  return operator === '=' && left.type === AST_NODE_TYPES.Identifier && isConcatOf(right, left.name)
    ? left
    : undefined;
}

function declaredStart(definition: TSESLint.Scope.Definition): TSESTree.Node | undefined {
  return definition.type === DefinitionType.Variable
    ? (definition.node.init ?? undefined)
    : undefined;
}

function loopCopyVariable(
  context: Context,
  node: TSESTree.AssignmentExpression,
): TSESLint.Scope.Variable | undefined {
  const left = selfConcatTarget(node);
  const found = left && enclosingLoop(node, context);
  const definition = left && found && outsideDefinition(context, left, found);
  if (!(left && definition)) {
    return undefined;
  }
  return !onlyFixedRepeats(context.sourceCode, node, definition.name) &&
    isArrayValue(context, left, declaredStart(definition))
    ? findVariable(context, left, left.name)
    : undefined;
}

function accumulatorReceiver(
  node: TSESTree.CallExpression,
  reducer: Reducer,
): TSESTree.Identifier | undefined {
  const object =
    node.callee.type === AST_NODE_TYPES.MemberExpression ? node.callee.object : undefined;
  const first = reducer.node.params[0];
  return object?.type === AST_NODE_TYPES.Identifier &&
    first?.type === AST_NODE_TYPES.Identifier &&
    isConcatOf(node, first.name)
    ? object
    : undefined;
}

function enclosingReducer(node: TSESTree.Node, reducers: readonly Reducer[]): Reducer | undefined {
  return reducers.findLast((candidate) => contains(candidate.node, node));
}

function reduceConcatReducer(
  context: Context,
  node: TSESTree.CallExpression,
  reducers: readonly Reducer[],
): FunctionNode | undefined {
  const reducer = enclosingReducer(node, reducers);
  const object = reducer && accumulatorReceiver(node, reducer);
  return object !== undefined && isArrayValue(context, object, reducer?.start)
    ? reducer?.node
    : undefined;
}

function reduceCopy(
  context: Context,
  node: TSESTree.CallExpression,
  reducers: readonly Reducer[],
): string | undefined {
  const reducer = enclosingReducer(node, reducers);
  if (reducer === undefined) {
    return undefined;
  }
  const found = accumulatorCopy(node, reducer.node);
  const holds =
    found !== undefined &&
    (!found.needsArray || isArrayValue(context, found.receiver, reducer.start));
  return holds ? found.copy : undefined;
}

function reportCall(
  context: Context,
  node: TSESTree.CallExpression,
  reducers: readonly Reducer[],
): void {
  const reducer = enclosingReducer(node, reducers);
  if (reducer !== undefined && iteratesFixedList(context.sourceCode, reducer.node)) {
    return;
  }
  const found = reduceConcatReducer(context, node, reducers);
  if (found !== undefined) {
    context.report(fixable({ node, messageId: 'concat' }, concatReduceFix(context, found)));
    return;
  }
  const copy = reduceCopy(context, node, reducers);
  if (copy !== undefined) {
    context.report({ node, messageId: 'copy', data: { copy } });
    return;
  }
  const bytes = joinedBytes(context.sourceCode, node);
  if (bytes !== undefined) {
    context.report({ node, messageId: 'joinBytes', data: { name: bytes } });
  }
}

function reportAssignment(context: Context, node: TSESTree.AssignmentExpression): void {
  const variable = loopCopyVariable(context, node);
  if (variable !== undefined) {
    context.report(
      suggestible(
        { node, messageId: 'loopConcat', data: { name: nameOf(node.left) } },
        { messageId: 'pushOntoArray', plan: loopConcatFix(context, variable) },
      ),
    );
    return;
  }
  const name = propertyConcat(context.sourceCode, node, (value, start) =>
    isArrayValue(context, value, start),
  );
  if (name !== undefined) {
    context.report({ node, messageId: 'loopConcat', data: { name } });
  }
}

export const rule: TSESLint.RuleModule<MessageId, [], Docs> = {
  meta: {
    type: 'problem',
    fixable: 'code',
    hasSuggestions: true,
    docs: {
      description:
        'Do not concatenate onto or copy an accumulator on every step of reduce or a loop',
      requiresTypeChecking: true,
    },
    schema: [],
    messages: {
      concat:
        'Concatenating onto the accumulator copies it on every step, so the work grows with the square of the list. Build the result in one pass (`flatMap`, `Object.fromEntries(items.map(...))`, `Object.groupBy`), or push into an array created before the loop. An exception fits only when the list is always tiny.',
      copy: 'Copying the accumulator with `{{copy}}` on every step of `reduce` makes the work grow with the square of the list. Build the result in one pass (`flatMap`, `Object.fromEntries(items.map(...))`, `Object.groupBy`), or change a fresh accumulator created for this `reduce` in place and return it. An exception fits only when the list is always tiny.',
      loopCopy:
        'This loop copies `{{name}}` with `{{copy}}` on every pass, so the work grows with the square of the list. Create it once before the loop and change it in place. An exception fits only when the list is always tiny.',
      joinBytes:
        '`Buffer.concat` copies all of `{{name}}` again for every chunk, so the work grows with the square of the data. Collect the chunks in an array and join them once at the end. An exception fits only when the data is always tiny.',
      pushOntoArray:
        'Push onto the array in place instead of copying it on every pass. This changes the array in place, so it is offered only when nothing else holds the array during the loop.',
      loopConcat:
        'This loop copies `{{name}}` with `concat` on every pass, so the work grows with the square of the list. Build the result in one pass (`flatMap`, `Object.fromEntries(items.map(...))`), or push into an array created before the loop. An exception fits only when the list is always tiny.',
    },
  },
  create(context) {
    const reducers: Reducer[] = [];
    return {
      CallExpression(node) {
        const reducer = reducerOf(node);
        if (reducer !== undefined) {
          reducers.push(reducer);
        }
        reportCall(context, node, reducers);
      },
      AssignmentExpression(node) {
        reportAssignment(context, node);
      },
      NewExpression(node) {
        const found = collectionCopy(context.sourceCode, node);
        if (found !== undefined) {
          context.report({ node, messageId: 'loopCopy', data: found });
        }
      },
    };
  },
};
