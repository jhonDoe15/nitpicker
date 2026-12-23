import type TypeScript from 'typescript';
import { ts } from '../../typed/typescript-views.mts';
import { functionNamed, MAX_DEPTH, plain } from './hook-resolution.mts';

export type Want = string | number | undefined;
export type Kind = 'object' | 'array' | 'function';
type Source = TypeScript.SourceFile;
type Body = TypeScript.Block | TypeScript.Expression;
type Scope = {
  readonly source: Source;
  readonly constants: readonly TypeScript.VariableDeclaration[];
  readonly depth: number;
};

export const HOOK_NAME = /^use[A-Z]/u;

function named(source: Source, name: string, want: Want, depth: number): Kind | undefined {
  const found = functionNamed(source, name, depth);
  return found === undefined || found.body === null
    ? undefined
    : returned(found.source, found.body, want, depth + 1);
}

type Collected = {
  readonly returns: (TypeScript.Expression | undefined)[];
  readonly constants: TypeScript.VariableDeclaration[];
};

function collect(node: TypeScript.Node, found: Collected): void {
  if (ts.isFunctionLike(node) || ts.isClassLike(node)) {
    return;
  }
  if (ts.isReturnStatement(node)) {
    found.returns.push(node.expression);
  }
  if (ts.isVariableDeclarationList(node) && (node.flags & ts.NodeFlags.Const) !== 0) {
    found.constants.push(...node.declarations);
  }
  ts.forEachChild(node, (child) => collect(child, found));
}

function returned(source: Source, body: Body, want: Want, depth: number): Kind | undefined {
  if (!ts.isBlock(body)) {
    return value({ source, constants: [], depth }, body, want);
  }
  const last = body.statements.at(-1);
  if (last === undefined || !(ts.isReturnStatement(last) || ts.isThrowStatement(last))) {
    return undefined;
  }
  const found: Collected = { returns: [], constants: [] };
  ts.forEachChild(body, (child) => collect(child, found));
  const scope = { source, constants: found.constants, depth };
  const kinds = found.returns.map((each) =>
    each === undefined ? undefined : value(scope, each, want),
  );
  return kinds.every((kind) => kind !== undefined) ? kinds[0] : undefined;
}

function propertyOf(
  scope: Scope,
  object: TypeScript.ObjectLiteralExpression,
  key: string,
): Kind | undefined {
  for (const each of object.properties.toReversed()) {
    if (ts.isSpreadAssignment(each) || ts.isComputedPropertyName(each.name)) {
      return undefined;
    }
    if ((each.name as TypeScript.Identifier).text === key) {
      if (ts.isMethodDeclaration(each)) {
        return 'function';
      }
      if (ts.isShorthandPropertyAssignment(each)) {
        return value(scope, each.name, undefined);
      }
      return ts.isPropertyAssignment(each) ? value(scope, each.initializer, undefined) : undefined;
    }
  }
  return undefined;
}

function elementOf(
  scope: Scope,
  array: TypeScript.ArrayLiteralExpression,
  index: number,
): Kind | undefined {
  const before = array.elements.slice(0, index + 1);
  const element = before[index];
  return element === undefined || before.some(ts.isSpreadElement)
    ? undefined
    : value(scope, element, undefined);
}

function constant(scope: Scope, name: string): TypeScript.Expression | undefined {
  const found = scope.constants.filter(
    (each) => ts.isIdentifier(each.name) && each.name.text === name,
  );
  return found.length === 1 ? found[0]?.initializer : undefined;
}

function literalValue(
  scope: Scope,
  node: TypeScript.Expression,
  want: Want,
): Kind | undefined | null {
  if (ts.isObjectLiteralExpression(node)) {
    if (typeof want === 'string') {
      return propertyOf(scope, node, want);
    }
    return want === undefined ? 'object' : undefined;
  }
  if (ts.isArrayLiteralExpression(node)) {
    if (typeof want === 'number') {
      return elementOf(scope, node, want);
    }
    return want === undefined ? 'array' : undefined;
  }
  if (ts.isArrowFunction(node) || ts.isFunctionExpression(node)) {
    return want === undefined ? 'function' : undefined;
  }
  return null;
}

function value(scope: Scope, expression: TypeScript.Expression, want: Want): Kind | undefined {
  if (scope.depth > MAX_DEPTH) {
    return undefined;
  }
  const node = plain(expression);
  const deeper = { ...scope, depth: scope.depth + 1 };
  const literal = literalValue(deeper, node, want);
  if (literal !== null) {
    return literal;
  }
  if (ts.isIdentifier(node)) {
    const initializer = constant(scope, node.text);
    return initializer === undefined ? undefined : value(deeper, initializer, want);
  }
  if (ts.isConditionalExpression(node)) {
    const first = value(deeper, node.whenTrue, want);
    return first !== undefined && value(deeper, node.whenFalse, want) !== undefined
      ? first
      : undefined;
  }
  if (ts.isCallExpression(node)) {
    const callee = plain(node.expression);
    return ts.isIdentifier(callee) && constant(scope, callee.text) === undefined
      ? named(scope.source, callee.text, want, deeper.depth)
      : undefined;
  }
  return undefined;
}

export function freshHookValue(source: Source, hook: string, want: Want): Kind | undefined {
  return HOOK_NAME.test(hook) ? named(source, hook, want, 0) : undefined;
}
