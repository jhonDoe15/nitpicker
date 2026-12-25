import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Ranged, SourceCode } from '../../../typed/node-views.mts';
import { ancestorsOf, contains } from '../../../analysis/ancestry/ancestry.mts';
import { isFunction } from '../../../typed/syntax-views.mts';
import { LOOPS, repeatedRole, repeats, someNode } from '../repeated-runs.mts';
import { onlyFixedRepeats } from './fixed-repeats.mts';

const LEAVING = new Set<string>([
  AST_NODE_TYPES.BreakStatement,
  AST_NODE_TYPES.ReturnStatement,
  AST_NODE_TYPES.ThrowStatement,
]);

function lastStatement(node: TSESTree.Node): TSESTree.Node | undefined {
  if (node.type === AST_NODE_TYPES.BlockStatement) {
    return node.body.at(-1);
  }
  return node.type === AST_NODE_TYPES.SwitchCase ? node.consequent.at(-1) : undefined;
}

function exitOf(node: TSESTree.Node): TSESTree.Node | undefined {
  if (LEAVING.has(node.type)) {
    return node;
  }
  const last = lastStatement(node);
  if (last === undefined || !LEAVING.has(last.type)) {
    return undefined;
  }
  const skips = someNode(node, (child) => child.type === AST_NODE_TYPES.ContinueStatement);
  return skips ? undefined : last;
}

type Around = {
  readonly repeating: readonly TSESTree.Node[];
  readonly between: readonly TSESTree.Node[];
};

function leavesEveryRepeat(exit: TSESTree.Node, { repeating, between }: Around): boolean {
  if (exit.type === AST_NODE_TYPES.ThrowStatement) {
    return !between.some((node) => node.type === AST_NODE_TYPES.TryStatement);
  }
  if (exit.type === AST_NODE_TYPES.ReturnStatement) {
    return repeating.every((node) => LOOPS.has(node.type));
  }
  const [only, more] = repeating;
  return (
    more === undefined &&
    only !== undefined &&
    LOOPS.has(only.type) &&
    !between.some((node) => node.type === AST_NODE_TYPES.SwitchStatement)
  );
}

export function runsOnce(node: TSESTree.Node, boundary: Ranged): boolean {
  const ancestors = ancestorsOf(node);
  const repeating = ancestors.filter(
    (ancestor) => !contains(ancestor, boundary) && repeats(ancestor),
  );
  const [nearest] = repeating;
  if (nearest === undefined) {
    return false;
  }
  const between = ancestors.slice(0, ancestors.indexOf(nearest));
  if (between.some((ancestor) => isFunction(ancestor))) {
    return false;
  }
  return between.some((ancestor) => {
    const exit = exitOf(ancestor);
    return exit !== undefined && leavesEveryRepeat(exit, { repeating, between });
  });
}

export function isRepeated(
  sourceCode: SourceCode,
  node: TSESTree.Node,
  boundary: TSESTree.Node,
): boolean {
  const role = repeatedRole(node, boundary);
  return (
    role !== undefined &&
    role !== 'handler' &&
    !onlyFixedRepeats(sourceCode, node, boundary) &&
    !runsOnce(node, boundary)
  );
}
