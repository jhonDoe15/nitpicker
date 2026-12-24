import type TypeScript from 'typescript';
import { wordsOf as untypedWordsOf } from '../../../../../../shared/naming/secret-words.mts';
import { descendantsOf, parentOf, ts, withoutParentheses } from '../typed/typescript-views.mts';
import { appendAll } from '../../../../../../shared/lists/lists.mts';
import { chainEnd } from '../../../../../../shared/traversal.mts';

const wordsOf: (name: string) => string[] = untypedWordsOf;
const INCLUDING = new Set(['including', 'include', 'includes', 'with']);
const COLLECTION_NOUNS = new Set([
  'items',
  'elements',
  'list',
  'rows',
  'records',
  'entries',
  'nodes',
]);
const MAX_DEPTH = 2;

export type ParameterSlot = {
  readonly owner: TypeScript.Node;
  readonly position: number;
};

function namesIncludeDeleted(name: string): boolean {
  const words = wordsOf(name);
  const last = words.length - (COLLECTION_NOUNS.has(String(words.at(-1))) ? 1 : 0);
  return words[last - 1] === 'deleted' && INCLUDING.has(String(words[last - 2]));
}

function declarationOf(
  checker: TypeScript.TypeChecker,
  identifier: TypeScript.Identifier,
): TypeScript.Declaration | undefined {
  return checker.getSymbolAtLocation(identifier)?.valueDeclaration;
}

function initializerOf(
  checker: TypeScript.TypeChecker,
  identifier: TypeScript.Identifier,
): TypeScript.Expression | undefined {
  const declaration = declarationOf(checker, identifier);
  const constant =
    declaration !== undefined &&
    ts.isVariableDeclaration(declaration) &&
    (ts.getCombinedNodeFlags(declaration) & ts.NodeFlags.Const) !== 0;
  return constant ? declaration.initializer : undefined;
}

function chainParts(node: TypeScript.Node): TypeScript.Node[] {
  if (ts.isPropertyAccessExpression(node)) {
    return [node.name, node.expression];
  }
  if (ts.isCallExpression(node)) {
    return isMethodCall(node, 'from') || isObjectValues(node)
      ? [...node.arguments]
      : [node.expression];
  }
  return isWrappedExpression(node) ? [node.expression] : [];
}

function isWrappedExpression(node: TypeScript.Node) {
  return (
    ts.isParenthesizedExpression(node) ||
    ts.isNonNullExpression(node) ||
    ts.isAsExpression(node) ||
    ts.isElementAccessExpression(node)
  );
}

type Step = { readonly node: TypeScript.Node; readonly depth: number };

function stepsFrom(checker: TypeScript.TypeChecker, { node, depth }: Step): Step[] {
  const initializer =
    ts.isIdentifier(node) && depth < MAX_DEPTH ? initializerOf(checker, node) : undefined;
  const next = chainParts(node).map((part) => ({ node: part, depth }));
  return initializer === undefined ? next : [{ node: initializer, depth: depth + 1 }, ...next];
}

export function expressionIncludesDeleted(
  checker: TypeScript.TypeChecker,
  expression: TypeScript.Node,
): boolean {
  const pending: Step[] = [{ node: expression, depth: 0 }];
  for (const step of pending) {
    if (ts.isIdentifier(step.node) && namesIncludeDeleted(step.node.text)) {
      return true;
    }
    appendAll(pending, stepsFrom(checker, step));
  }
  return false;
}

function isMethodCall(node: TypeScript.CallExpression, name: string): boolean {
  return ts.isPropertyAccessExpression(node.expression) && node.expression.name.text === name;
}

function isObjectValues(node: TypeScript.CallExpression): boolean {
  return (
    isMethodCall(node, 'values') &&
    ts.isPropertyAccessExpression(node.expression) &&
    ts.isIdentifier(node.expression.expression) &&
    node.expression.expression.text === 'Object'
  );
}

function passedArgument(node: TypeScript.CallExpression): TypeScript.Expression | undefined {
  const passes =
    isObjectValues(node) || (isMethodCall(node, 'from') && node.arguments.length === 1);
  return passes ? node.arguments[0] : undefined;
}

export function innerReceiver(node: TypeScript.Expression): TypeScript.Expression | undefined {
  if (!ts.isCallExpression(node)) {
    return undefined;
  }
  const argument = passedArgument(node);
  if (argument !== undefined) {
    return withoutParentheses(argument);
  }
  return isMethodCall(node, 'values') && ts.isPropertyAccessExpression(node.expression)
    ? withoutParentheses(node.expression.expression)
    : undefined;
}

function passedThrough(receiver: TypeScript.Expression): TypeScript.Expression {
  return chainEnd(withoutParentheses(receiver), innerReceiver);
}

export function parameterSlot(
  checker: TypeScript.TypeChecker,
  receiver: TypeScript.Expression,
): ParameterSlot | undefined {
  const node = passedThrough(receiver);
  const declaration = ts.isIdentifier(node) ? declarationOf(checker, node) : undefined;
  if (declaration === undefined || !ts.isParameter(declaration)) {
    return undefined;
  }
  const owner = declaration.parent;
  return { owner, position: owner.parameters.indexOf(declaration) };
}

type Passes = { calls: number; including: number };

function declaredName(owner: TypeScript.Node): string | undefined {
  const named =
    ts.isFunctionDeclaration(owner) ||
    ts.isMethodDeclaration(owner) ||
    ts.isFunctionExpression(owner);
  return named && owner.name !== undefined && ts.isIdentifier(owner.name)
    ? owner.name.text
    : undefined;
}

function ownerName(owner: TypeScript.Node): string | undefined {
  const parent = parentOf(owner);
  const holder = parent !== undefined && ts.isVariableDeclaration(parent) ? parent.name : undefined;
  return (
    declaredName(owner) ??
    (holder !== undefined && ts.isIdentifier(holder) ? holder.text : undefined)
  );
}

export function calleeNameOf(call: TypeScript.CallExpression): string | undefined {
  const { expression } = call;
  if (ts.isIdentifier(expression)) {
    return expression.text;
  }
  return ts.isPropertyAccessExpression(expression) ? expression.name.text : undefined;
}

export type CallSites = Map<TypeScript.Node, Map<number, Passes>>;

export type Scan = {
  readonly checker: TypeScript.TypeChecker;
  readonly names: ReadonlySet<string>;
  readonly sites: CallSites;
};

function recordCall(scan: Scan, call: TypeScript.CallExpression): void {
  const name = calleeNameOf(call);
  const owner =
    name !== undefined && scan.names.has(name)
      ? scan.checker.getResolvedSignature(call)?.declaration
      : undefined;
  if (owner === undefined) {
    return;
  }
  const positions = scan.sites.get(owner) ?? new Map<number, Passes>();
  countPasses(scan.checker, positions, call);
  scan.sites.set(owner, positions);
}

function countPasses(
  checker: TypeScript.TypeChecker,
  positions: Map<number, Passes>,
  call: TypeScript.CallExpression,
): void {
  for (const [position, argument] of call.arguments.entries()) {
    const passes = positions.get(position) ?? { calls: 0, including: 0 };
    passes.calls += 1;
    passes.including += expressionIncludesDeleted(checker, argument) ? 1 : 0;
    positions.set(position, passes);
  }
}

export function recordCallSites(scan: Scan, file: TypeScript.SourceFile): void {
  for (const node of descendantsOf(file)) {
    if (ts.isCallExpression(node)) {
      recordCall(scan, node);
    }
  }
}

export function receivesIncludingDeleted(slot: ParameterSlot, sites: CallSites): boolean {
  const passes = sites.get(slot.owner)?.get(slot.position);
  return passes !== undefined && passes.calls > 0 && passes.including === passes.calls;
}

export function namesOfOwners(slots: readonly ParameterSlot[]): Set<string> {
  return new Set(slots.flatMap((slot) => ownerName(slot.owner) ?? []));
}
