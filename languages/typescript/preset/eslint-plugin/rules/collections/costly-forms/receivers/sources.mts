import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { FileContext, SourceCode } from '../../../typed/node-views.mts';
import { chainOf } from '../../../../../../../../shared/traversal.mts';
import { variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import {
  calledMember,
  memberChain,
  memberName,
  memberNames,
  outerOf,
  unwrapped,
} from '../repeated-runs.mts';
import { aliasedReferences, stepAbove, type Held, type Step } from './aliasing/aliases.mts';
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

function holderOf(parent: TSESTree.Node | undefined, outer: TSESTree.Node): boolean {
  return (
    parent?.type === AST_NODE_TYPES.ObjectExpression ||
    (parent?.type === AST_NODE_TYPES.Property && parent.value === outer)
  );
}

function containerOf(node: TSESTree.Node): TSESTree.Node | undefined {
  const outer = outerOf(node);
  const { parent } = outer;
  if (parent?.type === AST_NODE_TYPES.ArrayExpression) {
    return isHookDependency(parent) ? undefined : parent;
  }
  return holderOf(parent, outer) ? parent : undefined;
}

function isArgument(parent: TSESTree.Node | undefined, outer: TSESTree.Node): boolean {
  const called =
    parent?.type === AST_NODE_TYPES.CallExpression || parent?.type === AST_NODE_TYPES.NewExpression;
  return called && parent.callee !== outer && !isObjectRead(parent);
}

function isHandedOver(node: TSESTree.Node): boolean {
  const outer = outerOf(node);
  const { parent } = outer;
  if (parent?.type === AST_NODE_TYPES.VariableDeclarator) {
    return parent.init === outer && parent.id.type === AST_NODE_TYPES.Identifier;
  }
  return parent?.type === AST_NODE_TYPES.AssignmentExpression || isArgument(parent, outer);
}

function handsOver(node: TSESTree.Node): boolean {
  return chainOf(node, containerOf).slice(-1).some(isHandedOver);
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

function writesAt(node: TSESTree.Node): boolean {
  const step = stepAbove(node);
  return (
    step !== undefined &&
    (isAssignmentTarget(step.member) ||
      (isCallee(step.member) && !KEEPING_METHODS.has(String(step.name))))
  );
}

function writesBelow(node: TSESTree.Node): boolean {
  return chainOf(node, memberReadFrom).slice(-1).some(writesAt);
}

function changesElsewhere({ member, name }: Step): boolean {
  return isAssignmentTarget(member) ? name === undefined : isCallee(member);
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
    for (const alias of aliasedReferences(sourceCode, stepped(held))) {
      queue.push(alias);
    }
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

function walkPath(reference: TSESTree.Node, path: readonly string[]): boolean | TSESTree.Node {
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
  return node;
}

function changesThrough(
  sourceCode: SourceCode,
  reference: TSESTree.Node,
  path: readonly string[],
): boolean {
  if (path.length === 0 && readsAsLodashList(sourceCode, reference)) {
    return false;
  }
  const reached = walkPath(reference, path);
  return typeof reached === 'boolean' ? reached : handsOver(reached) || writesBelow(reached);
}

function pathOf(node: TSESTree.Node): { root: TSESTree.Identifier; path: string[] } | undefined {
  const chain = memberChain(node);
  const root = chain.at(-1);
  const path = memberNames(chain.slice(0, -1));
  return root?.type === AST_NODE_TYPES.Identifier && path ? { root, path } : undefined;
}

export function unchangedBoundary(
  context: FileContext,
  node: TSESTree.Node,
): TSESTree.Node | undefined {
  const found = pathOf(node);
  if (found === undefined || isShortList(context, node)) {
    return undefined;
  }
  const variable = variableNamed(context.sourceCode, found.root);
  const changed = variable?.references.some(
    (reference) =>
      !reference.init &&
      (reference.isWrite() || changesPath(context.sourceCode, reference.identifier, found.path)),
  );
  return changed === false ? declarationOf(variable) : undefined;
}

function objectValuesOf(call: TSESTree.CallExpression): TSESTree.Node | undefined {
  const callee = calledMember(call);
  return isObjectRead(call) && callee && memberName(callee) === VALUES
    ? call.arguments[0]
    : undefined;
}

function ownValuesOf(node: TSESTree.Node): TSESTree.Node | undefined {
  const call = unwrapped(node);
  if (call.type !== AST_NODE_TYPES.CallExpression || call.arguments.length > 0) {
    return undefined;
  }
  const callee = calledMember(call);
  return callee && memberName(callee) === VALUES ? callee.object : undefined;
}

function valuesOf(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return objectValuesOf(node);
  }
  const [only, more] = node.type === AST_NODE_TYPES.ArrayExpression ? node.elements : [];
  return more === undefined && only?.type === AST_NODE_TYPES.SpreadElement
    ? ownValuesOf(only.argument)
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

function otherSource(context: FileContext, node: TSESTree.Node): Omit<Source, 'name'> | undefined {
  const inner = fallbackOf(node) ?? valuesOf(node) ?? node;
  const boundary = unchangedBoundary(context, inner);
  return boundary && { boundary, plain: false };
}

export function sourceOf(context: FileContext, receiver: TSESTree.Node): Source | undefined {
  if (isShortList(context, receiver)) {
    return undefined;
  }
  const text = context.sourceCode.getText(receiver);
  const name = receiver.type === AST_NODE_TYPES.LogicalExpression ? `(${text})` : text;
  if (receiver.type === AST_NODE_TYPES.Identifier) {
    const boundary = variableBoundary(context.sourceCode, receiver);
    return boundary && { boundary, plain: true, name };
  }
  const field =
    receiver.type === AST_NODE_TYPES.MemberExpression && thisField(receiver) !== undefined;
  const found = field ? fieldSource(context.sourceCode, receiver) : otherSource(context, receiver);
  return found && { ...found, name };
}
