import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../security/security-values.mts';
import { hasOnlyTypeFlags } from '../../support/checked-types.mts';
import { calleeName, isFunction } from '../../typed/syntax-views.mts';
import { ts } from '../../typed/typescript-views.mts';
import { passNodes, targetNames, writtenTarget } from '../bounded/pass-changes.mts';
import { isReference, patternNames } from '../repeats/loop-names.mts';
import {
  assignedBindings,
  type Binding,
  declaredBindings,
  picksItem,
  takesPicked,
} from '../repeats/picked-items.mts';
import { descendants, type EnclosingLoop, type VisitorKeys } from '../shapes/loop-shapes.mts';

type LoopPass = { readonly found: EnclosingLoop; readonly context: Context };
type Found = (node: TSESTree.Node) => boolean;

const CONVERSIONS = new Set(['Number', 'parseInt', 'parseFloat', 'get']);
const ARITHMETIC = 'Math';
const LENGTH = 'length';
const SIZES = new Set([LENGTH, 'size', 'count']);

function itemPatterns({ callback, loop }: EnclosingLoop): readonly TSESTree.Node[] {
  if (callback !== undefined) {
    return callback.params.slice(0, 1);
  }
  const walks =
    loop.type === AST_NODE_TYPES.ForOfStatement || loop.type === AST_NODE_TYPES.ForInStatement;
  return walks && loop.left.type === AST_NODE_TYPES.VariableDeclaration
    ? loop.left.declarations.map(({ id }) => id)
    : [];
}

function counterPatterns({ callback, loop }: EnclosingLoop): readonly TSESTree.Node[] {
  if (callback !== undefined) {
    return callback.params.slice(1);
  }
  return loop.type === AST_NODE_TYPES.ForStatement &&
    loop.init?.type === AST_NODE_TYPES.VariableDeclaration
    ? loop.init.declarations.map(({ id }) => id)
    : [];
}

function isMeasure(node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return calleeName(node) === LENGTH;
  }
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const { callee } = node;
  if (node.arguments.length === 0) {
    return SIZES.has(calleeName(callee));
  }
  const computes =
    callee.type === AST_NODE_TYPES.MemberExpression && calleeName(callee.object) === ARITHMETIC;
  return !(computes || CONVERSIONS.has(calleeName(callee)));
}

function isStep(node: TSESTree.Node): boolean {
  return node.type !== AST_NODE_TYPES.AssignmentExpression || node.operator !== '=';
}

function isReadOf(node: TSESTree.Node, name: string): boolean {
  const { parent } = node;
  const written = parent?.type === AST_NODE_TYPES.AssignmentExpression && parent.left === node;
  return !written && calleeName(node) === name;
}

function steppedNames(
  nodes: readonly TSESTree.Node[],
  bindings: readonly Binding[],
  context: Context,
): string[] {
  const { visitorKeys } = context.sourceCode;
  return nodes.flatMap((node) => {
    const target = writtenTarget(node);
    const names = target === undefined ? [] : targetNames(target);
    return isStep(node)
      ? names
      : names.filter((name) =>
          takesPicked([node], bindings, {
            picks: (each) => isReadOf(each, name),
            visitorKeys,
          }),
        );
  });
}

function isIndex(node: TSESTree.Node): boolean {
  const { parent } = node;
  return (
    parent?.type === AST_NODE_TYPES.MemberExpression && parent.computed && parent.property === node
  );
}

function fieldsRead(bound: TSESTree.Node, target: TSESTree.Node, keys: VisitorKeys): string[] {
  const names = new Set(patternNames(target));
  const reads = descendants(bound, keys, isFunction);
  if (target.type !== AST_NODE_TYPES.Identifier) {
    return reads
      .filter(isReference)
      .map(({ name }) => name)
      .filter((name) => names.has(name));
  }
  return reads
    .filter((node) => node.type === AST_NODE_TYPES.MemberExpression)
    .filter(({ object }) => isReference(object) && names.has(object.name))
    .map(calleeName)
    .filter((name) => name !== '');
}

export function isRange(
  [start, end]: readonly TSESTree.Node[],
  found: EnclosingLoop,
  { sourceCode: { visitorKeys } }: Context,
): boolean {
  if (start === undefined || end === undefined) {
    return false;
  }
  return declaredBindings(passNodes(found, visitorKeys)).some(({ target }) => {
    const ends = fieldsRead(end, target, visitorKeys);
    return fieldsRead(start, target, visitorKeys).some((from) => ends.some((to) => to !== from));
  });
}

export function measuresItem(
  bound: TSESTree.Node,
  source: TSESTree.Node,
  { found, context }: LoopPass,
): boolean {
  const { visitorKeys } = context.sourceCode;
  const nodes = passNodes(found, visitorKeys);
  const bindings = [...declaredBindings(nodes), ...assignedBindings(nodes)];
  function holds(node: TSESTree.Node, picks: Found): boolean {
    return takesPicked([node], bindings, { picks, visitorKeys });
  }
  const items = new Set(itemPatterns(found).flatMap(patternNames));
  function isItem(node: TSESTree.Node): boolean {
    return (
      picksItem(node) ||
      (isReference(node) &&
        items.has(node.name) &&
        !hasOnlyTypeFlags(context, node, ts.TypeFlags.NumberLike))
    );
  }
  if (!holds(bound, (node) => isMeasure(node) && holds(node, isItem))) {
    return false;
  }
  const moving = new Set([
    ...counterPatterns(found).flatMap(patternNames),
    ...steppedNames(nodes, bindings, context),
    ...targetNames(source),
  ]);
  return !holds(bound, (node) => moving.has(calleeName(node)) && !isIndex(node));
}
