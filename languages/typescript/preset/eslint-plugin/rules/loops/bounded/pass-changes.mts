import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../security/security-values.mts';
import { calleeName, isFunction } from '../../typed/syntax-views.mts';
import { bodyDeclaredNames, itemNames, patternNames } from '../repeats/loop-names.mts';
import { outerNames } from '../repeats/polling-loops.mts';
import { descendants, type EnclosingLoop, type VisitorKeys } from '../shapes/loop-shapes.mts';

const RESIZING_METHODS = new Set(['shift', 'pop', 'splice', 'push', 'unshift', 'next', 'dequeue']);

export function passNodes(found: EnclosingLoop, visitorKeys: VisitorKeys): TSESTree.Node[] {
  const repeated = found.callback ?? found.loop;
  const update = 'update' in repeated ? (repeated.update ?? undefined) : undefined;
  return [repeated.body, update]
    .filter((root) => root !== undefined)
    .flatMap((root) => descendants(root, visitorKeys, isFunction));
}

export function targetNames(target: TSESTree.Node): string[] {
  return [...patternNames(target), calleeName(target)].filter((name) => name !== '');
}

export function writtenTarget(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.AssignmentExpression) {
    return node.left;
  }
  if (node.type === AST_NODE_TYPES.UpdateExpression) {
    return node.argument;
  }
  if (
    node.type !== AST_NODE_TYPES.CallExpression ||
    node.callee.type !== AST_NODE_TYPES.MemberExpression
  ) {
    return undefined;
  }
  return RESIZING_METHODS.has(calleeName(node.callee)) ? node.callee.object : undefined;
}

function writtenNames(node: TSESTree.Node): string[] {
  const target = writtenTarget(node);
  return target === undefined ? [] : targetNames(target);
}

export function ownNames(found: EnclosingLoop, visitorKeys: VisitorKeys): Set<string> {
  return new Set([
    ...itemNames(found, visitorKeys),
    ...bodyDeclaredNames(found.callback ?? found.loop, visitorKeys),
  ]);
}

export function changingNames(found: EnclosingLoop, context: Context): Set<string> {
  const { visitorKeys } = context.sourceCode;
  return new Set([
    ...ownNames(found, visitorKeys),
    ...passNodes(found, visitorKeys).flatMap(writtenNames),
    ...outerNames(found.callback ?? found.loop, context),
  ]);
}
