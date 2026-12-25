import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../../../rules/security/security-values.mts';
import { descendants } from '../../../../rules/loops/shapes/loop-shapes.mts';
import type { SourceCode } from '../../../../rules/typed/node-views.mts';
import { ancestorsOf } from '../../../../rules/analysis/ancestry/ancestry.mts';
import {
  isFunction,
  isNamedMember,
  type FunctionNode,
} from '../../../../rules/typed/syntax-views.mts';
import { isSafeUse } from './safe-use.mts';
import { isStatementIn, statementHolding, type LoopCall } from './statements.mts';

const CALLBACK_METHODS = new Set(['map', 'forEach']);

function awaitedHolder(
  mapCall: TSESTree.CallExpression,
): TSESTree.CallExpression | TSESTree.AwaitExpression {
  let node = mapCall;
  const wrapper = node.parent;
  if (
    wrapper.type === AST_NODE_TYPES.CallExpression &&
    isNamedMember(wrapper.callee, 'Promise', 'all') &&
    wrapper.arguments.length === 1
  ) {
    node = wrapper;
  }
  return node.parent.type === AST_NODE_TYPES.AwaitExpression ? node.parent : node;
}

function holderOf(mapCall: TSESTree.CallExpression): TSESTree.Statement | undefined {
  const { parent } = awaitedHolder(mapCall);
  if (parent.type === AST_NODE_TYPES.VariableDeclarator) {
    const declaration = parent.parent;
    return declaration.declarations.length === 1 ? declaration : undefined;
  }
  const isStatement =
    parent.type === AST_NODE_TYPES.ExpressionStatement ||
    parent.type === AST_NODE_TYPES.ReturnStatement;
  return isStatement ? parent : undefined;
}

function isAsyncContext(sourceCode: SourceCode, statement: TSESTree.Statement): boolean {
  const owner = ancestorsOf(statement).find(isFunction);
  return owner === undefined ? sourceCode.ast.sourceType === 'module' : owner.async;
}

function isHoistable(sourceCode: SourceCode, statement: TSESTree.Statement): boolean {
  return isStatementIn(statement) && isAsyncContext(sourceCode, statement);
}

function awaitsBefore(
  sourceCode: SourceCode,
  body: TSESTree.BlockStatement,
  statement: TSESTree.Statement,
): boolean {
  return body.body
    .slice(0, body.body.indexOf(statement))
    .some((before) =>
      descendants(before, sourceCode.visitorKeys, isFunction).some(
        (node) => node.type === AST_NODE_TYPES.AwaitExpression,
      ),
    );
}

type Callback = {
  readonly mapCall: TSESTree.CallExpression;
  readonly iterable: TSESTree.Expression;
  readonly body: TSESTree.BlockStatement;
  readonly item: TSESTree.Identifier;
};

function iteratedBy(mapCall: TSESTree.Node): TSESTree.Expression | undefined {
  if (
    mapCall.type !== AST_NODE_TYPES.CallExpression ||
    mapCall.callee.type !== AST_NODE_TYPES.MemberExpression ||
    mapCall.callee.computed ||
    mapCall.callee.property.type !== AST_NODE_TYPES.Identifier ||
    !CALLBACK_METHODS.has(mapCall.callee.property.name) ||
    mapCall.arguments.length !== 1
  ) {
    return undefined;
  }
  return mapCall.callee.object;
}

function soleParameter(fn: FunctionNode): TSESTree.Identifier | undefined {
  const [item] = fn.params;
  return fn.type === AST_NODE_TYPES.ArrowFunctionExpression &&
    fn.async &&
    fn.params.length === 1 &&
    item?.type === AST_NODE_TYPES.Identifier
    ? item
    : undefined;
}

function callbackShape(fn: FunctionNode): Callback | undefined {
  const mapCall = fn.parent;
  const iterable = iteratedBy(mapCall);
  const item = soleParameter(fn);
  if (
    mapCall.type !== AST_NODE_TYPES.CallExpression ||
    iterable === undefined ||
    item === undefined ||
    fn.body.type !== AST_NODE_TYPES.BlockStatement
  ) {
    return undefined;
  }
  return { mapCall, iterable, body: fn.body, item };
}

export function callbackCall(
  context: Context,
  call: TSESTree.CallExpression,
  fn: FunctionNode,
): LoopCall | undefined {
  const shape = callbackShape(fn);
  if (shape === undefined) {
    return undefined;
  }
  const { iterable, body, item } = shape;
  const hoistBefore = holderOf(shape.mapCall);
  const statement = statementHolding(body, call);
  if (hoistBefore === undefined || statement === undefined) {
    return undefined;
  }
  if (
    !isHoistable(context.sourceCode, hoistBefore) ||
    !isSafeUse(context, { iterable, item, body, call }) ||
    awaitsBefore(context.sourceCode, body, statement)
  ) {
    return undefined;
  }
  return {
    hoistBefore,
    iterable,
    item,
    body,
    range: fn.range,
    statement,
    sequential: false,
    loop: undefined,
  };
}
