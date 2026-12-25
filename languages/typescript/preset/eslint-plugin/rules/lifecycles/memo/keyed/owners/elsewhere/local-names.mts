import type TypeScript from 'typescript';
import { cachedValue } from '../../../../../../../../../../shared/values/caching/cached-value.mts';
import { descendantsOf, ts } from '../../../../../typed/typescript-views.mts';
import { functionAround, isInline } from './calls.mts';

type Node = TypeScript.Node;
type Named =
  | TypeScript.VariableDeclaration
  | TypeScript.BindingElement
  | TypeScript.ParameterDeclaration
  | TypeScript.FunctionDeclaration;
type Uses = { readonly nodes: readonly Node[] | undefined };
type ScopeNames = {
  readonly declared: Map<string, Named>;
  readonly used: Map<string, Node[]>;
  readonly held: Map<string, Uses>;
};

const scopes = new WeakMap<Node, ScopeNames>();

function functionsBetween(node: Node, outer: Node): Node[] {
  const inner = functionAround(node);
  return inner === undefined || inner === outer ? [] : [inner, ...functionsBetween(inner, outer)];
}

function isEndlessLoop(node: Node): boolean {
  return (
    ((ts.isWhileStatement(node) || ts.isDoStatement(node)) &&
      node.expression.kind === ts.SyntaxKind.TrueKeyword) ||
    (ts.isForStatement(node) && node.condition === undefined) ||
    (ts.isForOfStatement(node) && node.awaitModifier !== undefined)
  );
}

function isInEndlessLoop(node: Node, scope: Node): boolean {
  const around = ts.findAncestor(node, (each) => each === scope || isEndlessLoop(each));
  return around !== undefined && around !== scope;
}

function isNamed(node: Node): node is Named {
  return (
    ts.isVariableDeclaration(node) ||
    ts.isBindingElement(node) ||
    ts.isParameter(node) ||
    ts.isFunctionDeclaration(node)
  );
}

function isKeyOrDeclared(name: Node): boolean {
  const { parent } = name;
  return (
    (isNamed(parent) || ts.isPropertyAccessExpression(parent) || ts.isPropertyAssignment(parent)) &&
    (parent.name === name || ts.isBindingElement(parent))
  );
}

function declaredName(node: Node): string | undefined {
  return isNamed(node) && node.name !== undefined && ts.isIdentifier(node.name)
    ? node.name.text
    : undefined;
}

function readScope(scope: Node): ScopeNames {
  const declared = new Map<string, Named>();
  const used = new Map<string, Node[]>();
  for (const node of descendantsOf(scope)) {
    const name = declaredName(node);
    if (name !== undefined && isNamed(node) && functionAround(node) === scope) {
      declared.set(name, declared.get(name) ?? node);
    }
    if (ts.isIdentifier(node) && !isKeyOrDeclared(node)) {
      cachedValue(used, node.text, () => []).push(node);
    }
  }
  return { declared, used, held: new Map() };
}

function namesOf(scope: Node): ScopeNames {
  return cachedValue(scopes, scope, () => readScope(scope));
}

function declarationFor(use: Node, name: string): Named | undefined {
  const scope = functionAround(use);
  return scope === undefined
    ? undefined
    : (namesOf(scope).declared.get(name) ?? declarationFor(scope, name));
}

export function boundNames(pattern: TypeScript.BindingName): string[] {
  return ts.isIdentifier(pattern)
    ? [pattern.text]
    : pattern.elements.flatMap((element) =>
        ts.isBindingElement(element) ? boundNames(element.name) : [],
      );
}

function heldUses(name: string, scope: Node): Uses {
  const uses = namesOf(scope).used.get(name) ?? [];
  const nodes = uses.some((use) => isInEndlessLoop(use, scope))
    ? undefined
    : uses.flatMap((use) => [use, ...functionsBetween(use, scope)]);
  return { nodes };
}

export function usesOf(name: string, near: Node): readonly Node[] | undefined {
  const declaration = declarationFor(near, name);
  const scope = declaration && functionAround(declaration);
  return scope && cachedValue(namesOf(scope).held, name, () => heldUses(name, scope)).nodes;
}

function startOf(value: Node): Node {
  return ts.isPropertyAccessExpression(value) || ts.isCallExpression(value)
    ? startOf(value.expression)
    : value;
}

export function isMadeHere(name: TypeScript.Identifier): boolean {
  const declaration = declarationFor(name, name.text);
  if (declaration === undefined || !ts.isVariableDeclaration(declaration)) {
    return false;
  }
  const start = declaration.initializer && startOf(declaration.initializer);
  return (
    start !== undefined &&
    (ts.isNewExpression(start) ||
      ts.isArrayLiteralExpression(start) ||
      ts.isObjectLiteralExpression(start))
  );
}

export function isClosure(value: Node): boolean {
  if (!ts.isIdentifier(value)) {
    return isInline(value);
  }
  const declaration = declarationFor(value, value.text);
  return (
    declaration !== undefined &&
    (ts.isFunctionDeclaration(declaration) ||
      (ts.isVariableDeclaration(declaration) &&
        declaration.initializer !== undefined &&
        isInline(declaration.initializer)))
  );
}
