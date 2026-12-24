import type TypeScript from 'typescript';
import { cachedValue } from '../../../../../../../shared/values/caching/cached-value.mts';
import type { ProgramScope } from '../../program-rules/typed-program-rule.mts';
import { enclosingFunction } from '../../record-scope/ownership-checks.mts';
import { calleeName } from '../../request-inputs/sources/request-calls.mts';
import { descendantsOf, ts } from '../../typed/typescript-views.mts';
import type { FilterValue } from './filter-values.mts';
import { checksIn, type Checks, type Test } from './value-checks.mts';
import { ARRAY_FILTER } from './value-origins.mts';
import {
  declarationOf,
  initializerOf,
  ownerOf,
  plainText,
  rootOf,
  sourceTexts,
  textsOf,
  unwrapped,
} from './value-paths.mts';

type Texts = ReadonlySet<string>;
type Guarded = {
  readonly value: FilterValue;
  readonly query: TypeScript.CallExpression;
  readonly scope: ProgramScope;
};
type Alias = { readonly texts: Texts; readonly from: number };

const OUTCOME = /^(?:err|error|errors|ok|success)$/u;
const checked = new WeakMap<TypeScript.SourceFile, Checks>();

function holds(outer: TypeScript.Node | undefined, node: TypeScript.Node): boolean {
  return outer === undefined || (outer.pos <= node.pos && node.end <= outer.end);
}

function names(node: TypeScript.Node, texts: Texts): boolean {
  return (
    (ts.isIdentifier(node) || ts.isPropertyAccessExpression(node)) &&
    !ts.isPropertyAccessExpression(node.parent) &&
    texts.has(plainText(node))
  );
}

function reads(tree: TypeScript.Node, texts: Texts): boolean {
  return [tree, ...descendantsOf(tree)].some((node) => names(node, texts));
}

function isAnswer(value: TypeScript.Expression): boolean {
  const answer = unwrapped(value);
  return (
    ts.isPrefixUnaryExpression(answer) ||
    ts.isBinaryExpression(answer) ||
    (ts.isCallExpression(answer) && calleeName(answer) === 'Boolean')
  );
}

function readsAnswer(tree: TypeScript.Node, texts: Texts, scope: ProgramScope): boolean {
  return [tree, ...descendantsOf(tree)]
    .filter((node) => ts.isIdentifier(node))
    .map((node) => initializerOf(node, scope))
    .some((value) => value !== undefined && isAnswer(value) && reads(value, texts));
}

function passes({ holder, condition }: Test, texts: Texts): boolean {
  return (
    ts.isIfStatement(holder) &&
    [condition, ...descendantsOf(condition)].some(
      (node) => ts.isCallExpression(node) && node.arguments.some((given) => names(given, texts)),
    )
  );
}

function outcomesBeside(declaration: TypeScript.Declaration): string[] {
  const pattern = ts.isBindingElement(declaration) ? ownerOf(declaration) : undefined;
  return pattern !== undefined &&
    ts.isVariableDeclaration(pattern) &&
    ts.isObjectBindingPattern(pattern.name)
    ? pattern.name.elements.map(({ name }) => plainText(name)).filter((name) => OUTCOME.test(name))
    : [];
}

function aliasOf(
  value: TypeScript.Expression,
  declaration: TypeScript.Declaration,
  scope: ProgramScope,
): Alias | undefined {
  const owner = ownerOf(declaration);
  if (!ts.isVariableDeclaration(owner)) {
    return undefined;
  }
  const source = sourceTexts(value, scope);
  return { texts: new Set([...source, ...outcomesBeside(declaration)]), from: owner.end };
}

function isFiltered(rows: TypeScript.Expression, scope: ProgramScope): boolean {
  const list = initializerOf(rows, scope) ?? rows;
  return ts.isCallExpression(list) && calleeName(list) === ARRAY_FILTER;
}

function isFilteredItem(declaration: TypeScript.Declaration, scope: ProgramScope): boolean {
  const list = ownerOf(declaration).parent.parent;
  if (ts.isForOfStatement(list)) {
    return isFiltered(list.expression, scope);
  }
  return (
    ts.isCallExpression(list) &&
    ts.isPropertyAccessExpression(list.expression) &&
    isFiltered(list.expression.expression, scope)
  );
}

function isCheckedBy(call: TypeScript.CallExpression, root: string): boolean {
  return call.arguments.some((given) => plainText(rootOf(given)) === root);
}

type Known = {
  readonly guarded: Guarded;
  readonly own: Texts;
  readonly bound: Texts;
  readonly alias: Alias | undefined;
};

function precedes(node: TypeScript.Node, { value, query }: Guarded): boolean {
  return node.end <= query.pos && holds(enclosingFunction(node), value.value);
}

function isUnseen({ condition, leaving }: Test, { value }: FilterValue): boolean {
  return (
    enclosingFunction(condition) !== enclosingFunction(value) ||
    condition.pos >= value.end ||
    leaving === 'call'
  );
}

function decides(test: Test, { guarded, own, bound, alias }: Known): boolean {
  const { condition } = test;
  const byName =
    (isUnseen(test, guarded.value) && reads(condition, own)) || reads(condition, bound);
  const bySource =
    alias !== undefined && condition.pos >= alias.from && reads(condition, alias.texts);
  return byName || bySource || readsAnswer(condition, own, guarded.scope) || passes(test, own);
}

function isDecidedBefore(guarded: Guarded, declaration: TypeScript.Declaration | undefined) {
  const { value, query, scope } = guarded;
  const root = plainText(rootOf(value.value));
  const known: Known = {
    guarded,
    own: new Set(textsOf(value.value)),
    bound: new Set([value.bound].filter((text) => text !== undefined)),
    alias: declaration === undefined ? undefined : aliasOf(value.value, declaration, scope),
  };
  const { calls, tests } = cachedValue(checked, scope.sourceFile, () => checksIn(scope));
  return (
    calls.some((call) => precedes(call, guarded) && isCheckedBy(call, root)) ||
    tests.some(
      (test) =>
        precedes(test.condition, guarded) &&
        (test.leaving !== undefined || holds(test.holder, query)) &&
        decides(test, known),
    )
  );
}

export function isGuarded(guarded: Guarded): boolean {
  const { value, scope } = guarded;
  const root = rootOf(value.value);
  if (root.kind === ts.SyntaxKind.ThisKeyword) {
    return isDecidedBefore(guarded, undefined);
  }
  if (!ts.isIdentifier(root)) {
    return false;
  }
  const declaration = declarationOf(root, scope);
  const filtered = declaration !== undefined && isFilteredItem(declaration, scope);
  return filtered || isDecidedBefore(guarded, declaration);
}
