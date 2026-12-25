import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { chainOf, variableNamed, type SourceCode } from '../../../typed/node-views.mts';
import {
  calledMember,
  memberChain,
  memberName,
  memberNames,
  outerOf,
  unwrapped,
} from '../repeated-runs.mts';
import { fieldSource, thisField } from './field.mts';
import { isMutation, KEEPING_METHODS } from './uses.mts';
import { isShortList } from './written/short-lists.mts';
import { isAssignmentTarget, isHookDependency, isReadOnlyUse } from './read-only-uses.mts';
import { readsAsLodashList } from './lodash-imports.mts';

const { DefinitionType } = TSESLint.Scope;

const VALUES = 'values';
const OBJECT_READS = new Set(['entries', 'keys', VALUES]);

export type Source = {
  readonly boundary: TSESTree.Node;
  readonly plain: boolean;
  readonly name: string;
};

function declarationOf(variable: TSESLint.Scope.Variable | undefined): TSESTree.Node | undefined {
  const definition = variable?.defs[0];
  if (definition?.type === DefinitionType.Variable) {
    return definition.parent;
  }
  return definition?.type === DefinitionType.Parameter ? definition.node : undefined;
}

function variableBoundary(
  sourceCode: SourceCode,
  identifier: TSESTree.Identifier,
): TSESTree.Node | undefined {
  const variable = variableNamed(sourceCode, identifier);
  const references = variable?.references.filter((reference) => !reference.init) ?? [];
  const changed = references.some(
    (reference) =>
      reference.isWrite() ||
      isMutation(reference.identifier) ||
      !(isReadOnlyUse(reference.identifier) || readsAsLodashList(sourceCode, reference.identifier)),
  );
  return changed ? undefined : declarationOf(variable);
}

function isObjectRead(call: TSESTree.Node): boolean {
  if (call.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const callee = unwrapped(call.callee);
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    callee.object.name === 'Object' &&
    OBJECT_READS.has(memberName(callee) ?? '')
  );
}

function containerOf(node: TSESTree.Node): TSESTree.Node | undefined {
  const outer = outerOf(node);
  const { parent } = outer;
  if (parent?.type === AST_NODE_TYPES.ArrayExpression) {
    return isHookDependency(parent) ? undefined : parent;
  }
  if (parent?.type === AST_NODE_TYPES.ObjectExpression) {
    return parent;
  }
  return parent?.type === AST_NODE_TYPES.Property && parent.value === outer ? parent : undefined;
}

function handsOver(node: TSESTree.Node): boolean {
  const outer = outerOf(chainOf(node, containerOf).at(-1) ?? node);
  const { parent } = outer;
  if (
    parent?.type === AST_NODE_TYPES.CallExpression ||
    parent?.type === AST_NODE_TYPES.NewExpression
  ) {
    return parent.callee !== outer && !isObjectRead(parent);
  }
  if (parent?.type === AST_NODE_TYPES.VariableDeclarator) {
    return parent.init === outer && parent.id.type === AST_NODE_TYPES.Identifier;
  }
  return parent?.type === AST_NODE_TYPES.AssignmentExpression && parent.right === outer;
}

type Step = { readonly member: TSESTree.MemberExpression; readonly name: string | undefined };

function stepAbove(node: TSESTree.Node): Step | undefined {
  const outer = outerOf(node);
  const { parent } = outer;
  return parent?.type === AST_NODE_TYPES.MemberExpression && parent.object === outer
    ? { member: parent, name: memberName(parent) }
    : undefined;
}

function isCallee(node: TSESTree.Node): boolean {
  const outer = outerOf(node);
  return outer.parent?.type === AST_NODE_TYPES.CallExpression && outer.parent.callee === outer;
}

function memberReadFrom(node: TSESTree.Node): TSESTree.Node | undefined {
  const step = stepAbove(node);
  return step && !isAssignmentTarget(step.member) && !isCallee(step.member)
    ? step.member
    : undefined;
}

function writesBelow(node: TSESTree.Node): boolean {
  const step = stepAbove(chainOf(node, memberReadFrom).at(-1) ?? node);
  if (step === undefined) {
    return false;
  }
  return (
    isAssignmentTarget(step.member) ||
    (isCallee(step.member) && !KEEPING_METHODS.has(step.name ?? ''))
  );
}

function changesElsewhere({ member, name }: Step): boolean {
  return isAssignmentTarget(member) ? name === undefined : isCallee(member);
}

type Held = { readonly reference: TSESTree.Node; readonly path: readonly string[] };

function patternAlias(
  pattern: TSESTree.ObjectPattern,
  [name, ...path]: readonly string[],
): { alias: TSESTree.Node; path: readonly string[] } | undefined {
  const property = pattern.properties.find(
    (entry): entry is TSESTree.Property =>
      entry.type === AST_NODE_TYPES.Property &&
      entry.key.type === AST_NODE_TYPES.Identifier &&
      entry.key.name === name,
  );
  return property && { alias: property.value, path };
}

function aliasOf({ reference, path }: Held) {
  const outer = outerOf(reference);
  const { parent } = outer;
  if (parent?.type === AST_NODE_TYPES.VariableDeclarator && parent.init === outer) {
    return parent.id.type === AST_NODE_TYPES.ObjectPattern
      ? patternAlias(parent.id, path)
      : undefined;
  }
  const holder = parent?.type === AST_NODE_TYPES.SpreadElement ? parent.parent : undefined;
  const declarator = holder?.type === AST_NODE_TYPES.ObjectExpression ? holder.parent : undefined;
  return declarator?.type === AST_NODE_TYPES.VariableDeclarator
    ? { alias: declarator.id, path }
    : undefined;
}

function aliasedReferences(sourceCode: SourceCode, held: Held): Held[] {
  const found = aliasOf(held);
  if (found?.alias.type !== AST_NODE_TYPES.Identifier) {
    return [];
  }
  const references = variableNamed(sourceCode, found.alias)?.references ?? [];
  return references
    .filter((reference) => !reference.init && !reference.isWrite())
    .map(({ identifier }) => ({ reference: identifier, path: found.path }));
}

function changesPath(
  sourceCode: SourceCode,
  reference: TSESTree.Node,
  path: readonly string[],
): boolean {
  const queue: Held[] = [{ reference, path }];
  for (const held of queue) {
    if (changesThrough(sourceCode, held.reference, held.path)) {
      return true;
    }
    queue.push(...aliasedReferences(sourceCode, stepped(held)));
  }
  return false;
}

function stepped({ reference, path }: Held): Held {
  let node = reference;
  for (const [index, name] of path.entries()) {
    const step = stepAbove(node);
    if (step?.name !== name) {
      return { reference: node, path: path.slice(index) };
    }
    node = step.member;
  }
  return { reference: node, path: [] };
}

function changesThrough(
  sourceCode: SourceCode,
  reference: TSESTree.Node,
  path: readonly string[],
): boolean {
  if (path.length === 0 && readsAsLodashList(sourceCode, reference)) {
    return false;
  }
  let node = reference;
  for (const name of path) {
    const step = stepAbove(node);
    if (step?.name !== name) {
      return step === undefined ? handsOver(node) : changesElsewhere(step);
    }
    if (isAssignmentTarget(step.member)) {
      return true;
    }
    node = step.member;
  }
  return handsOver(node) || writesBelow(node);
}

function pathOf(node: TSESTree.Node): { root: TSESTree.Identifier; path: string[] } | undefined {
  const chain = memberChain(node);
  const root = chain.at(-1);
  const path = memberNames(chain.slice(0, -1));
  return root?.type === AST_NODE_TYPES.Identifier && path ? { root, path } : undefined;
}

export function unchangedBoundary(
  sourceCode: SourceCode,
  node: TSESTree.Node,
): TSESTree.Node | undefined {
  const found = pathOf(node);
  if (found === undefined || isShortList(sourceCode, found.root)) {
    return undefined;
  }
  const variable = variableNamed(sourceCode, found.root);
  const changed = variable?.references.some(
    (reference) =>
      !reference.init &&
      (reference.isWrite() || changesPath(sourceCode, reference.identifier, found.path)),
  );
  return changed === false ? declarationOf(variable) : undefined;
}

function valuesOf(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    const [only] = node.arguments;
    const callee = calledMember(node);
    return isObjectRead(node) && callee && memberName(callee) === VALUES ? only : undefined;
  }
  const [only, more] = node.type === AST_NODE_TYPES.ArrayExpression ? node.elements : [];
  if (more !== undefined || only?.type !== AST_NODE_TYPES.SpreadElement) {
    return undefined;
  }
  const call = unwrapped(only.argument);
  const callee =
    call.type === AST_NODE_TYPES.CallExpression && call.arguments.length === 0
      ? unwrapped(call.callee)
      : undefined;
  return callee?.type === AST_NODE_TYPES.MemberExpression && memberName(callee) === VALUES
    ? callee.object
    : undefined;
}

function fallbackOf(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type !== AST_NODE_TYPES.LogicalExpression || node.operator === '&&') {
    return undefined;
  }
  const right = unwrapped(node.right);
  return right.type === AST_NODE_TYPES.ArrayExpression && right.elements.length === 0
    ? node.left
    : undefined;
}

function otherSource(
  sourceCode: SourceCode,
  node: TSESTree.Node,
): Omit<Source, 'name'> | undefined {
  const inner = fallbackOf(node) ?? valuesOf(node) ?? node;
  const boundary = unchangedBoundary(sourceCode, inner);
  return boundary && { boundary, plain: false };
}

export function sourceOf(sourceCode: SourceCode, receiver: TSESTree.Node): Source | undefined {
  if (isShortList(sourceCode, receiver)) {
    return undefined;
  }
  const text = sourceCode.getText(receiver);
  const name = receiver.type === AST_NODE_TYPES.LogicalExpression ? `(${text})` : text;
  if (receiver.type === AST_NODE_TYPES.Identifier) {
    const boundary = variableBoundary(sourceCode, receiver);
    return boundary && { boundary, plain: true, name };
  }
  const field =
    receiver.type === AST_NODE_TYPES.MemberExpression && thisField(receiver) !== undefined;
  const found = field ? fieldSource(sourceCode, receiver) : otherSource(sourceCode, receiver);
  return found && { ...found, name };
}
