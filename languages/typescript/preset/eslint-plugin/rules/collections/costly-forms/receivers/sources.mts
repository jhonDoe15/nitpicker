import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  ancestorsOf,
  contains,
  variableNamed,
  type SourceCode,
} from '../../../typed/node-views.mts';
import { memberName, outerOf, unwrapped } from '../repeated-runs.mts';
import { isShortList } from '../scans/fixed-repeats.mts';
import { fieldSource, thisField } from './field.mts';
import { isMutation, KEEPING_METHODS } from './uses.mts';
import { isAssignmentTarget, isHookDependency, isReadOnlyUse } from './read-only-uses.mts';
import { readsAsLodashList } from '../matches/lodash.mts';

const { DefinitionType } = TSESLint.Scope;

const OBJECT_READS = new Set(['entries', 'keys', 'values']);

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

function handsOver(node: TSESTree.Node): boolean {
  const outer = outerOf(node);
  const { parent } = outer;
  switch (parent?.type) {
    case AST_NODE_TYPES.CallExpression:
    case AST_NODE_TYPES.NewExpression:
      return parent.callee !== outer && !isObjectRead(parent);
    case AST_NODE_TYPES.ArrayExpression:
      return !isHookDependency(parent) && handsOver(parent);
    case AST_NODE_TYPES.ObjectExpression:
      return handsOver(parent);
    case AST_NODE_TYPES.Property:
      return parent.value === outer && handsOver(parent);
    case AST_NODE_TYPES.VariableDeclarator:
      return parent.init === outer && parent.id.type === AST_NODE_TYPES.Identifier;
    case AST_NODE_TYPES.AssignmentExpression:
      return parent.right === outer;
    default:
      return false;
  }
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

function writesBelow(node: TSESTree.Node): boolean {
  const step = stepAbove(node);
  if (step === undefined) {
    return false;
  }
  if (isAssignmentTarget(step.member)) {
    return true;
  }
  return isCallee(step.member) ? !KEEPING_METHODS.has(step.name ?? '') : writesBelow(step.member);
}

function changesPath(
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
      if (step === undefined) {
        return handsOver(node);
      }
      return isAssignmentTarget(step.member) ? step.name === undefined : isCallee(step.member);
    }
    if (isAssignmentTarget(step.member)) {
      return true;
    }
    node = step.member;
  }
  return handsOver(node) || writesBelow(node);
}

function pathOf(node: TSESTree.Node): { root: TSESTree.Identifier; path: string[] } | undefined {
  const value = unwrapped(node);
  if (value.type === AST_NODE_TYPES.Identifier) {
    return { root: value, path: [] };
  }
  if (value.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const inner = pathOf(value.object);
  const name = memberName(value);
  return inner && name !== undefined
    ? { root: inner.root, path: [...inner.path, name] }
    : undefined;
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
    return isObjectRead(node) &&
      memberName(unwrapped(node.callee) as TSESTree.MemberExpression) === 'values'
      ? only
      : undefined;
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
  return callee?.type === AST_NODE_TYPES.MemberExpression && memberName(callee) === 'values'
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
