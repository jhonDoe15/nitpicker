import type TypeScript from 'typescript';
import { chainEnd, chainOf } from '../../../../../../../shared/traversal.mts';
import type { ProgramScope } from '../../program-rules/typed-program-rule.mts';
import { ts } from '../../typed/typescript-views.mts';

const MARKS = /[\s?!]/gu;
const MAX_SOURCES = 4;
const UNDEFINED = 'undefined';

export function isUndefined(node: TypeScript.Expression): boolean {
  return ts.isVoidExpression(node) || (ts.isIdentifier(node) && node.text === UNDEFINED);
}

export function wrapped(node: TypeScript.Expression): TypeScript.Expression | undefined {
  return ts.isParenthesizedExpression(node) ||
    ts.isNonNullExpression(node) ||
    ts.isAsExpression(node) ||
    ts.isSatisfiesExpression(node)
    ? node.expression
    : undefined;
}

export function unwrapped(node: TypeScript.Expression): TypeScript.Expression {
  return chainEnd(node, wrapped);
}

function innerOf(node: TypeScript.Expression): TypeScript.Expression | undefined {
  if (ts.isPropertyAccessExpression(node) || ts.isElementAccessExpression(node)) {
    return node.expression;
  }
  return ts.isBinaryExpression(node) ? node.left : wrapped(node);
}

export function rootOf(value: TypeScript.Expression): TypeScript.Expression {
  return chainEnd(value, innerOf);
}

export function plainText(node: TypeScript.Node): string {
  return node.getText().replaceAll(MARKS, '');
}

export function textsOf(value: TypeScript.Expression): string[] {
  return chainOf(value, innerOf).map(plainText);
}

export function declarationOf(
  name: TypeScript.Identifier,
  { checker }: ProgramScope,
): TypeScript.Declaration | undefined {
  const symbol = ts.isShorthandPropertyAssignment(name.parent)
    ? checker.getShorthandAssignmentValueSymbol(name.parent)
    : checker.getSymbolAtLocation(name);
  return symbol?.valueDeclaration;
}

export function ownerOf(declaration: TypeScript.Declaration): TypeScript.Node {
  return chainEnd<TypeScript.Node>(declaration, (node) =>
    ts.isBindingElement(node) ? node.parent.parent : undefined,
  );
}

export function initializerOf(
  name: TypeScript.Expression,
  scope: ProgramScope,
): TypeScript.Expression | undefined {
  const declaration = ts.isIdentifier(name) ? declarationOf(name, scope) : undefined;
  return declaration !== undefined && ts.isVariableDeclaration(declaration)
    ? declaration.initializer
    : undefined;
}

type Source = { readonly text: string; readonly from: TypeScript.Expression | undefined };

function pickedFrom(declaration: TypeScript.Declaration | undefined): Source | undefined {
  if (declaration === undefined || !ts.isBindingElement(declaration)) {
    return undefined;
  }
  const { parent: pattern, propertyName, name } = declaration;
  const { parent: outer } = pattern;
  return ts.isObjectBindingPattern(pattern) && ts.isVariableDeclaration(outer)
    ? { text: `.${plainText(propertyName ?? name)}`, from: outer.initializer }
    : undefined;
}

function sourceOf(root: TypeScript.Expression, scope: ProgramScope): Source | undefined {
  const from = initializerOf(root, scope);
  if (from !== undefined || !ts.isIdentifier(root)) {
    return { text: '', from };
  }
  return pickedFrom(declarationOf(root, scope));
}

function accessText(value: TypeScript.Expression): string {
  return plainText(
    chainEnd(value, (node) => (ts.isBinaryExpression(node) ? node.left : wrapped(node))),
  );
}

function sourcePath(value: TypeScript.Expression, scope: ProgramScope): string {
  const steps = [value];
  let last = value;
  let rest = '';
  for (const current of steps) {
    last = current;
    const root = rootOf(current);
    const source = steps.length > MAX_SOURCES ? undefined : sourceOf(root, scope);
    if (source?.from !== undefined && ts.isIdentifier(rootOf(source.from))) {
      rest = source.text + accessText(current).slice(plainText(root).length) + rest;
      steps.push(source.from);
    }
  }
  return accessText(last) + rest;
}

export function sourceTexts(value: TypeScript.Expression, scope: ProgramScope): string[] {
  const source = sourcePath(value, scope);
  const parts = source === accessText(value) ? [] : source.split('.');
  return parts.map((_, index) => parts.slice(0, index + 1).join('.'));
}
