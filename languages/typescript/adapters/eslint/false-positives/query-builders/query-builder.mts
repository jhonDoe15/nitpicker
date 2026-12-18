import type TypeScript from 'typescript';
import { typescriptApi } from '../../../typed/typescript-program.mts';
import { type Report, ancestorsOf, callTaking, unwrapped } from '../report-nodes.mts';

const ts = typescriptApi();

const CALLBACKS = new Set([
  'modify',
  'where',
  'andWhere',
  'orWhere',
  'whereNot',
  'whereExists',
  'whereNotExists',
  'whereIn',
  'whereNotIn',
  'with',
  'union',
  'unionAll',
  'from',
]);

const BUILDER_METHODS = new Set([
  ...CALLBACKS,
  'select',
  'distinct',
  'join',
  'innerJoin',
  'leftJoin',
  'orderBy',
  'groupBy',
  'whereNull',
  'whereNotNull',
  'whereRaw',
  'orWhereRaw',
  'whereBetween',
  'as',
  'limit',
  'offset',
]);

function builderRoot(expression: TypeScript.Expression): TypeScript.Node | undefined {
  const chain = [unwrapped(expression)];
  for (const current of chain) {
    if (!ts.isCallExpression(current)) {
      return current;
    }
    const method = current.expression;
    if (!(ts.isPropertyAccessExpression(method) && BUILDER_METHODS.has(method.name.text))) {
      return undefined;
    }
    chain.push(unwrapped(method.expression));
  }
  return undefined;
}

function returnedCall(body: TypeScript.ConciseBody): TypeScript.CallExpression | undefined {
  const only = ts.isBlock(body) && body.statements.length === 1 ? body.statements[0] : undefined;
  const value = only !== undefined && ts.isReturnStatement(only) ? only.expression : body;
  const result = value === undefined ? undefined : unwrapped(value);
  return result !== undefined && ts.isCallExpression(result) ? result : undefined;
}

function returnsBuilder(
  callback: TypeScript.ArrowFunction | TypeScript.FunctionExpression,
): boolean {
  const returned = returnedCall(callback.body);
  if (returned === undefined) {
    return false;
  }
  const root = builderRoot(returned);
  const parameter = callback.parameters[0]?.name;
  if (root === undefined) {
    return false;
  }
  if (root.kind === ts.SyntaxKind.ThisKeyword) {
    return ts.isFunctionExpression(callback);
  }
  return (
    parameter !== undefined &&
    ts.isIdentifier(parameter) &&
    ts.isIdentifier(root) &&
    root.text === parameter.text
  );
}

function isKnexReceiver(expression: TypeScript.Expression): boolean {
  const chain = [unwrapped(expression)];
  for (const current of chain) {
    if (!(ts.isCallExpression(current) || ts.isPropertyAccessExpression(current))) {
      return ts.isIdentifier(current) && current.text === 'knex';
    }
    if (ts.isPropertyAccessExpression(current) && current.name.text === 'knex') {
      return true;
    }
    chain.push(unwrapped(current.expression));
  }
  return false;
}

type Node = TypeScript.Node;

type Callback = TypeScript.ArrowFunction | TypeScript.FunctionExpression;

function synchronousCallback(node: Node): Callback | undefined {
  const callback = [node, ...ancestorsOf(node)].find((candidate) => ts.isFunctionLike(candidate));
  if (
    callback === undefined ||
    !(ts.isArrowFunction(callback) || ts.isFunctionExpression(callback))
  ) {
    return undefined;
  }
  const isAsync = callback.modifiers?.some(
    (modifier) => modifier.kind === ts.SyntaxKind.AsyncKeyword,
  );
  return isAsync === true ? undefined : callback;
}

function isKnexCallbackArgument(callback: Callback): boolean {
  const method = callTaking(callback)?.expression;
  return (
    method !== undefined &&
    ts.isPropertyAccessExpression(method) &&
    CALLBACKS.has(method.name.text) &&
    isKnexReceiver(method.expression) &&
    returnsBuilder(callback)
  );
}

export function isQueryBuilderCallback({ node }: Report): boolean {
  const callback = synchronousCallback(node);
  return (
    callback !== undefined &&
    node.getStart() <= callback.body.getStart() &&
    isKnexCallbackArgument(callback)
  );
}
