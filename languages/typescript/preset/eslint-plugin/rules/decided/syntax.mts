import { type TSESTree } from '@typescript-eslint/utils';
import { isNode } from '../typed/node-views.mts';
import { depthFirst } from '../../../../../../shared/traversal.mts';
import { isFunction } from '../typed/syntax-views.mts';

const SKIPPED = new Set(['parent', 'loc', 'range', 'tokens', 'comments']);

function syntaxIn(value: unknown): TSESTree.Node[] {
  if (Array.isArray(value)) {
    return value.filter(isNode);
  }
  return isNode(value) ? [value] : [];
}

function syntaxChildren(node: TSESTree.Node): TSESTree.Node[] {
  return Object.keys(node)
    .filter((name) => !SKIPPED.has(name))
    .flatMap((name) => syntaxIn(Reflect.get(node, name)));
}

/** `root` and the syntax below it, without entering functions nested in it. */
export function inside(root: TSESTree.Node): Iterable<TSESTree.Node> {
  return depthFirst(root, (node) =>
    isFunction(node) && node !== root ? [] : syntaxChildren(node),
  );
}

/** The syntax of an expression outside the functions in it: none when it is a function itself. */
export function outsideFunctions(root: TSESTree.Node): Iterable<TSESTree.Node> {
  return depthFirst(root, (node) => (isFunction(node) ? [] : syntaxChildren(node)));
}
