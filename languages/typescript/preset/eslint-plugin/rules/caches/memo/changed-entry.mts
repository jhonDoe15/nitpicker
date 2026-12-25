import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { nodeChildren, type SourceCode } from '../../typed/node-views.mts';
import { depthFirst } from '../../../../../../../shared/traversal.mts';
import { identifiersIn, reachedVariables, variableOf, type Variable } from '../scope-names.mts';
import type { StoreCall } from './cache-calls.mts';

type Part = { readonly expression: TSESTree.Node; readonly target: Variable | undefined };
type Use = { readonly node: TSESTree.Node; readonly part: Part };
type Names = { readonly sourceCode: SourceCode; readonly scope: TSESLint.Scope.Scope };
export type Inputs = {
  readonly missing: ReadonlySet<Variable>;
  readonly inKey: ReadonlySet<Variable>;
};
type Entry = Names &
  Inputs & {
    readonly parts: readonly Part[];
    readonly readers: readonly TSESTree.Node[];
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

function reads(
  { sourceCode, scope }: Names,
  node: TSESTree.Node,
  wanted: ReadonlySet<Variable>,
): boolean {
  return [...reachedVariables(sourceCode, node, scope).keys()].some((variable) =>
    wanted.has(variable),
  );
}

function readsInput(entry: Entry, node: TSESTree.Node): boolean {
  return reads(entry, node, entry.missing);
}

function readsEntry(entry: Entry, node: TSESTree.Node): boolean {
  const { sourceCode, scope, parts, readers } = entry;
  const reached = reachedVariables(sourceCode, node, scope);
  const written = parts.filter(({ target }) => target !== undefined && reached.has(target));
  return [node, ...written.map(({ expression }) => expression)].some((value) =>
    [...depthFirst(value, nodeChildren)].some((child) => readers.includes(child)),
  );
}

/** Whether `value` is computed from the inputs of the key and a missing one, so it is not just a new item. */
export function isComputed(
  names: Names,
  { missing, inKey }: Inputs,
  value: TSESTree.Node,
): boolean {
  return reads(names, value, missing) && reads(names, value, inKey);
}

function standsBesideNewValue(entry: Entry, child: TSESTree.Node, parent: TSESTree.Node): boolean {
  if (parent.type === AST_NODE_TYPES.ObjectExpression) {
    return parent.properties.some(
      (property) =>
        property !== child && isComputed(entry, entry, property) && !readsEntry(entry, property),
    );
  }
  if (parent.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const index = parent.arguments.findIndex((argument) => argument === child);
  const before = parent.arguments.slice(0, Math.max(index, 0));
  const after = parent.arguments.slice(index + 1);
  return (
    before.some((argument) => readsInput(entry, argument)) &&
    before.some((argument) => reads(entry, argument, entry.inKey)) &&
    !after.some((argument) => readsInput(entry, argument))
  );
}

function mixedPlace(entry: Entry, child: TSESTree.Node, parent: TSESTree.Node): string | undefined {
  const isMixed = nodeChildren(parent).some(
    (sibling) => sibling !== child && readsInput(entry, sibling),
  );
  const isApart = FALLBACKS.has(parent.type) || standsBesideNewValue(entry, child, parent);
  const place = isApart ? APART : COMBINED;
  return isMixed ? place : undefined;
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
    const place = mixedPlace(entry, child, parent);
    if (place !== undefined) {
      return place;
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

function isMadeFrom(entry: Entry): boolean {
  const pending = entry.parts.flatMap((part) =>
    [...depthFirst(part.expression, nodeChildren)]
      .filter((node) => entry.readers.includes(node))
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

/** Whether the store changes the entry that was read, so that the missing inputs only add to it. */
export function isChangedEntry(names: Names, store: StoreCall, inputs: Inputs): boolean {
  const { sourceCode, scope } = names;
  const readers = store.readers.filter(
    ({ callee }) => sourceCode.getText(callee.property) === 'get',
  );
  const { missing, inKey } = inputs;
  const parts = partsOf(names, store.value);
  return isMadeFrom({ sourceCode, scope, missing, inKey, parts, readers });
}
