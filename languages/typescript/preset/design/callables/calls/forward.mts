import type { CallExpression, ConciseBody, Expression, Node, Statement } from 'typescript';
import { ts } from '../../syntax/typed.mts';
import { unwrap } from '../../syntax/nodes.mts';
import { acceptsPosition, declaredParameters } from '../signature/params.mts';
import { targetSite } from './targets.mts';
import type { Fact, Scope, Site } from '../../design-types.mts';

type Sole = { readonly expression: Expression; readonly returned: boolean };

function soleStatement(statements: readonly Statement[]): Sole | undefined {
  const [only, ...rest] = statements;
  if (only === undefined || rest.length > 0) {
    return undefined;
  }
  if (ts.isReturnStatement(only) && only.expression !== undefined) {
    return { expression: only.expression, returned: true };
  }
  return ts.isExpressionStatement(only)
    ? { expression: only.expression, returned: false }
    : undefined;
}

function bodyResult(body: ConciseBody): Sole | undefined {
  return ts.isBlock(body) ? soleStatement(body.statements) : { expression: body, returned: true };
}

function forwardable({ kind, node }: Site): Sole | undefined {
  const isCallable = kind === 'method' || kind === 'function';
  const isGenerator = 'asteriskToken' in node && node.asteriskToken !== undefined;
  return isCallable && !isGenerator
    ? ('body' in node && node.body && bodyResult(node.body)) || undefined
    : undefined;
}

function argumentIndex(scope: Scope, argument: Expression): number {
  if (!ts.isIdentifier(argument)) {
    return -1;
  }
  const declaration = scope.checker.getSymbolAtLocation(argument)?.valueDeclaration;
  const parameters = declaredParameters(scope.site.node);
  const parameter = parameters.find((candidate) => candidate === declaration);
  const index = parameter === undefined ? -1 : parameters.indexOf(parameter);
  const isPlain =
    parameter !== undefined && ts.isIdentifier(parameter.name) && !parameter.dotDotDotToken;
  return isPlain ? index : -1;
}

function isAsync(node: Node): boolean {
  return (ts.getEffectiveModifierFlags(node) & ts.ModifierFlags.Async) !== 0;
}

function isThenable(scope: Scope, call: Expression): boolean {
  return scope.checker.getTypeAtLocation(call).getProperty('then') !== undefined;
}

function forwardedCall(expression: Expression): CallExpression | undefined {
  const call = ts.isParenthesizedExpression(expression) ? unwrap(expression) : expression;
  const isPlainCall =
    ts.isCallExpression(call) &&
    !(call.flags & ts.NodeFlags.OptionalChain) &&
    !call.arguments.some(ts.isSpreadElement);
  return isPlainCall ? call : undefined;
}

function dropsPromise(scope: Scope, call: CallExpression, returned: boolean): boolean {
  return isAsync(scope.site.node) && !(returned && isThenable(scope, call));
}

function forwarding(scope: Scope) {
  const sole = forwardable(scope.site);
  const call = sole && forwardedCall(sole.expression);
  const target = call && targetSite(scope, call);
  return sole && call && target ? { sole, call, target } : undefined;
}

export function forwardFact(scope: Scope): Fact | undefined {
  const found = forwarding(scope);
  if (!found || dropsPromise(scope, found.call, found.sole.returned)) {
    return undefined;
  }
  const { sole, call, target } = found;
  const passed = call.arguments.map((argument) => argumentIndex(scope, argument));
  const fits = call.arguments.every((_, position) => acceptsPosition(target, position));
  return fits && passed.some((index) => index !== -1)
    ? { target: target.id, arguments: passed, returned: sole.returned }
    : undefined;
}
