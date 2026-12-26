import type TypeScript from 'typescript';
import { chainOf, typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import type { Passes } from '../typed/context-types.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';

const ts = typescriptApi();

export function emptyPasses(): Passes {
  return { all: false, names: new Set() };
}

export function allPasses(): Passes {
  return { all: true, names: new Set() };
}

function innerExpression(node: TypeScript.Expression): TypeScript.Expression | undefined {
  return ts.isParenthesizedExpression(node) ||
    ts.isAsExpression(node) ||
    ts.isSatisfiesExpression(node) ||
    ts.isNonNullExpression(node) ||
    ts.isTypeAssertionExpression(node)
    ? node.expression
    : undefined;
}

export function unwrapExpression(expression: TypeScript.Expression): TypeScript.Expression {
  return chainOf(expression, innerExpression).reduce((_outer, current) => current, expression);
}

export function calleeName(callee: TypeScript.Node): string | undefined {
  if (ts.isIdentifier(callee)) {
    return callee.text;
  }
  return ts.isPropertyAccessExpression(callee) ? callee.name.text : undefined;
}

function literalKeyName(name: TypeScript.PropertyName): string | undefined {
  if (ts.isIdentifier(name) || ts.isStringLiteralLike(name) || ts.isNumericLiteral(name)) {
    return name.text;
  }
  const computed = ts.isComputedPropertyName(name) ? unwrapExpression(name.expression) : undefined;
  return computed !== undefined && ts.isStringLiteralLike(computed) ? computed.text : undefined;
}

type KeyedProperty = Exclude<TypeScript.ObjectLiteralElementLike, TypeScript.SpreadAssignment>;

function addKey(property: KeyedProperty, passes: Passes): void {
  const key = literalKeyName(property.name);
  if (key === undefined) {
    passes.all = true;
  } else {
    passes.names.add(key);
  }
}

function addProperties(
  value: TypeScript.ObjectLiteralExpression,
  passes: Passes,
): TypeScript.Expression[] {
  for (const property of value.properties) {
    if (!ts.isSpreadAssignment(property)) {
      addKey(property, passes);
    }
  }
  return value.properties.filter(ts.isSpreadAssignment).map(({ expression }) => expression);
}

function addExpression(expression: TypeScript.Expression, passes: Passes): void {
  const pending = [expression];
  for (const next of pending) {
    const value = unwrapExpression(next);
    if (!ts.isObjectLiteralExpression(value)) {
      passes.all = true;
      continue;
    }
    appendAll(pending, addProperties(value, passes));
  }
}

export function objectPasses(expression: TypeScript.Expression): Passes {
  const passes = emptyPasses();
  addExpression(expression, passes);
  return passes;
}

function hasJsxChildren(element: TypeScript.Node): boolean {
  return (
    ts.isJsxElement(element) &&
    element.children.some((child) => !(ts.isJsxText(child) && child.containsOnlyTriviaWhiteSpaces))
  );
}

export function jsxPasses(
  opening: TypeScript.JsxOpeningElement | TypeScript.JsxSelfClosingElement,
): Passes {
  const passes = emptyPasses();
  for (const attribute of opening.attributes.properties) {
    if (ts.isJsxSpreadAttribute(attribute)) {
      addExpression(attribute.expression, passes);
    } else {
      passes.names.add(attribute.name.getText());
    }
  }
  const element = ts.isJsxOpeningElement(opening) ? opening.parent : undefined;
  if (element !== undefined && hasJsxChildren(element)) {
    passes.names.add('children');
  }
  return passes;
}
