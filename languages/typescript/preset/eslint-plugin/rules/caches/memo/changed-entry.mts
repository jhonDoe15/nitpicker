import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { depthFirst, nodeChildren, type SourceCode } from '../../typed/node-views.mts';
import { identifiersIn, reachedVariables, variableOf, type Variable } from '../scope-names.mts';
import type { StoreCall } from './cache-calls.mts';

type Part = { readonly expression: TSESTree.Node; readonly target: Variable | undefined };
type Use = { readonly node: TSESTree.Node; readonly part: Part };
type Names = { readonly sourceCode: SourceCode; readonly scope: TSESLint.Scope.Scope };
type Entry = Names & {
  readonly inputs: ReadonlySet<Variable>;
  readonly parts: readonly Part[];
};

const COMBINED = 'combined';
const WHOLE = 'whole';
const APART = 'apart';
const FALLBACKS = new Set<string>([
  AST_NODE_TYPES.ConditionalExpression,
  AST_NODE_TYPES.LogicalExpression,
]);
const TESTS = new Set(['!', 'typeof', '==', '!=', '===', '!==', '<', '<=', '>', '>=', 'in']);

function writtenParts(variable: Variable): Part[] {
  return variable.references.flatMap(({ writeExpr }) =>
    writeExpr === null || writeExpr === undefined
      ? []
      : [{ expression: writeExpr, target: variable }],
  );
}

function partsOf({ sourceCode, scope }: Names, value: TSESTree.Node): Part[] {
  return [
    { expression: value, target: undefined },
    ...[...reachedVariables(sourceCode, value, scope).keys()].flatMap(writtenParts),
  ];
}

function readsInput({ sourceCode, scope, inputs }: Entry, node: TSESTree.Node): boolean {
  return [...reachedVariables(sourceCode, node, scope).keys()].some((variable) =>
    inputs.has(variable),
  );
}

function placeOf(entry: Entry, { node, part }: Use): string {
  const path = [node];
  for (const child of path) {
    const { parent } = child;
    if (child === part.expression || parent === undefined) {
      return WHOLE;
    }
    if ('operator' in parent && TESTS.has(parent.operator)) {
      return APART;
    }
    const isMixed = nodeChildren(parent).some(
      (sibling) => sibling !== child && readsInput(entry, sibling),
    );
    if (isMixed) {
      return FALLBACKS.has(parent.type) ? APART : COMBINED;
    }
    path.push(parent);
  }
  return APART;
}

function usesOf({ sourceCode }: Names, variable: Variable, parts: readonly Part[]): Use[] {
  return parts.flatMap((part) =>
    identifiersIn(part.expression)
      .filter((identifier) => variableOf(sourceCode, identifier) === variable)
      .map((node) => ({ node, part })),
  );
}

function heldUses(entry: Entry, { part }: Use): Use[] {
  const { target } = part;
  if (target === undefined) {
    return [];
  }
  const own = entry.parts.filter((other) => other.target === target);
  const isAlsoComputed = own.some(
    (other) =>
      other !== part &&
      usesOf(entry, target, [other]).length === 0 &&
      readsInput(entry, other.expression),
  );
  return usesOf(entry, target, isAlsoComputed ? own : entry.parts);
}

function isMadeFrom(entry: Entry, readers: readonly TSESTree.Node[]): boolean {
  const pending = entry.parts.flatMap((part) =>
    [...depthFirst(part.expression, nodeChildren)]
      .filter((node) => readers.includes(node))
      .map((node): Use => ({ node, part })),
  );
  const followed = new Set<Variable | undefined>();
  for (const use of pending) {
    const place = placeOf(entry, use);
    if (place === COMBINED) {
      return true;
    }
    if (place === WHOLE && !followed.has(use.part.target)) {
      followed.add(use.part.target);
      appendAll(pending, heldUses(entry, use));
    }
  }
  return false;
}

export function isChangedEntry(
  names: Names,
  store: StoreCall,
  inputs: ReadonlySet<Variable>,
): boolean {
  const { sourceCode, scope } = names;
  const reads = store.readers.filter(({ callee }) => sourceCode.getText(callee.property) === 'get');
  return isMadeFrom({ sourceCode, scope, inputs, parts: partsOf(names, store.value) }, reads);
}
