import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Ranged } from '../typed/node-views.mts';
import { ancestorsOf, contains } from '../analysis/ancestry/ancestry.mts';

const EXITS = new Set<string>([AST_NODE_TYPES.ReturnStatement, AST_NODE_TYPES.ThrowStatement]);

export function endsIn(branch: TSESTree.Node | undefined, kinds: ReadonlySet<string>): boolean {
  const last = branch?.type === AST_NODE_TYPES.BlockStatement ? branch.body.at(-1) : branch;
  return last !== undefined && kinds.has(last.type);
}

export function endsInExit(branch: TSESTree.Node | undefined): boolean {
  return endsIn(branch, EXITS);
}

function branchesOf(node: TSESTree.Node): (TSESTree.Node | undefined)[] {
  if (
    node.type === AST_NODE_TYPES.IfStatement ||
    node.type === AST_NODE_TYPES.ConditionalExpression
  ) {
    return [node.consequent, node.alternate ?? undefined];
  }
  return node.type === AST_NODE_TYPES.SwitchStatement ? node.cases : [];
}

function exitsBefore(earlier: TSESTree.Node, later: Ranged): boolean {
  return ancestorsOf(earlier).some(
    (node) =>
      node.type === AST_NODE_TYPES.IfStatement &&
      node.range[1] <= later.range[0] &&
      [node.consequent, node.alternate ?? undefined].some(
        (branch) => branch !== undefined && contains(branch, earlier) && endsInExit(branch),
      ),
  );
}

export function inExclusiveBranches(left: TSESTree.Node, right: TSESTree.Node): boolean {
  if (exitsBefore(left, right)) {
    return true;
  }
  const outer = new Set(ancestorsOf(left));
  const branches = ancestorsOf(right)
    .filter((ancestor) => outer.has(ancestor))
    .slice(0, 1)
    .flatMap(branchesOf)
    .filter((branch) => branch !== undefined);
  const leftBranch = branches.find((branch) => contains(branch, left));
  const rightBranch = branches.find((branch) => contains(branch, right));
  return leftBranch !== undefined && rightBranch !== undefined && leftBranch !== rightBranch;
}
