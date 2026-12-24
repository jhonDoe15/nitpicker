import type TypeScript from 'typescript';
import { chainOf, typescriptApi } from '../../../adapters/typed/typescript-program.mts';

const ts = typescriptApi();

export type SymbolLookup = {
  readonly checker: TypeScript.TypeChecker;
  readonly names: ReadonlySet<string>;
};

function propertySymbol(
  node: TypeScript.PropertyAccessExpression,
  { checker, names }: SymbolLookup,
): TypeScript.Symbol | undefined {
  return names.has(node.name.text) ? checker.getSymbolAtLocation(node.name) : undefined;
}

function elementSymbol(
  node: TypeScript.ElementAccessExpression,
  { checker, names }: SymbolLookup,
): TypeScript.Symbol | undefined {
  const argument = node.argumentExpression;
  return ts.isStringLiteralLike(argument) && !names.has(argument.text)
    ? undefined
    : checker.getSymbolAtLocation(argument);
}

function destructuredSymbol(
  node: TypeScript.BindingElement,
  { checker, names }: SymbolLookup,
): TypeScript.Symbol | undefined {
  if (!ts.isObjectBindingPattern(node.parent)) {
    return undefined;
  }
  const name = writtenName(node.propertyName ?? node.name);
  return name !== undefined && names.has(name)
    ? checker.getTypeAtLocation(node.parent).getProperty(name)
    : undefined;
}

function writtenName(name: TypeScript.PropertyName | TypeScript.BindingName): string | undefined {
  const written = ts.isComputedPropertyName(name) ? name.expression : name;
  const literal = ts.isStringLiteralLike(written);
  return literal || (ts.isIdentifier(written) && written === name) ? written.text : undefined;
}

function patternAround(node: TypeScript.Node): TypeScript.Node | undefined {
  const { parent } = node;
  if (ts.isPropertyAssignment(parent)) {
    return parent.initializer === node ? parent.parent : undefined;
  }
  return ts.isArrayLiteralExpression(parent) ? parent : undefined;
}

function isAssigned(node: TypeScript.Node): boolean {
  const { parent } = node;
  return (
    (ts.isBinaryExpression(parent) &&
      parent.operatorToken.kind === ts.SyntaxKind.EqualsToken &&
      parent.left === node) ||
    (ts.isForOfStatement(parent) && parent.initializer === node)
  );
}

function isAssignmentTarget(pattern: TypeScript.ObjectLiteralExpression): boolean {
  return chainOf<TypeScript.Node>(pattern, patternAround).some(isAssigned);
}

function assignedSymbol(
  { name, parent }: TypeScript.ShorthandPropertyAssignment | TypeScript.PropertyAssignment,
  { checker, names }: SymbolLookup,
): TypeScript.Symbol | undefined {
  return ts.isIdentifier(name) && names.has(name.text) && isAssignmentTarget(parent)
    ? checker.getPropertySymbolOfDestructuringAssignment(name)
    : undefined;
}

export function accessedSymbol(
  node: TypeScript.Node,
  lookup: SymbolLookup,
): TypeScript.Symbol | undefined {
  if (ts.isPropertyAccessExpression(node)) {
    return propertySymbol(node, lookup);
  }
  if (ts.isElementAccessExpression(node)) {
    return elementSymbol(node, lookup);
  }
  if (ts.isShorthandPropertyAssignment(node) || ts.isPropertyAssignment(node)) {
    return assignedSymbol(node, lookup);
  }
  return ts.isBindingElement(node) ? destructuredSymbol(node, lookup) : undefined;
}
