import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberRoot, nameOf } from '../../typed/node-views.mts';
import { calleeName, isFunction } from '../../typed/syntax-views.mts';
import { argumentsOf, CURSOR, derivesFrom, nodesPerPass, resultNames } from '../paging-calls.mts';
import type { Call } from '../builders/chain-execution.mts';
import { declaredBindings, picksItem, takesPicked } from '../repeats/picked-items.mts';
import {
  descendants,
  exitsLoop,
  isTestedLoop,
  type LoopNode,
  type TestedLoop,
  type VisitorKeys,
} from '../shapes/loop-shapes.mts';

type Pass = { readonly nodes: readonly TSESTree.Node[]; readonly visitorKeys: VisitorKeys };

function holderName(node: TSESTree.Node): string | undefined {
  const root = memberRoot(node);
  return root.type === AST_NODE_TYPES.ThisExpression ? 'this' : nameOf(root);
}

function cursorHolders(call: Call, visitorKeys: VisitorKeys): ReadonlySet<string> {
  const holders = argumentsOf(call)
    .flatMap((argument) => descendants(argument, visitorKeys, isFunction))
    .filter((node) => node.type === AST_NODE_TYPES.MemberExpression)
    .filter((member) => CURSOR.test(calleeName(member)))
    .map(holderName);
  return new Set(holders.filter((holder) => holder !== undefined));
}

function isFieldOf(node: TSESTree.Node, holder: string): node is TSESTree.MemberExpression {
  return node.type === AST_NODE_TYPES.MemberExpression && holderName(node) === holder;
}

function readsHolder(test: TSESTree.Node, holder: string, visitorKeys: VisitorKeys): boolean {
  return descendants(test, visitorKeys, isFunction).some((node) => isFieldOf(node, holder));
}

function endsOnHolder(loop: TestedLoop, holder: string, { nodes, visitorKeys }: Pass): boolean {
  const leaving = nodes
    .filter((node) => node.type === AST_NODE_TYPES.IfStatement)
    .filter(({ consequent }) => exitsLoop(consequent, visitorKeys))
    .map(({ test }) => test);
  const { test } = loop;
  return [...leaving, ...(test === null ? [] : [test])].some((each) =>
    readsHolder(each, holder, visitorKeys),
  );
}

function valuesGiven(node: TSESTree.Node, holder: string): readonly TSESTree.Node[] {
  if (node.type === AST_NODE_TYPES.AssignmentExpression) {
    return isFieldOf(node.left, holder) ? [node.right] : [];
  }
  const given =
    node.type === AST_NODE_TYPES.CallExpression &&
    isFieldOf(node.callee, holder) &&
    node.callee.object.type !== AST_NODE_TYPES.MemberExpression;
  return given ? node.arguments : [];
}

export function followsHeldCursor(
  call: Call,
  loop: LoopNode | undefined,
  visitorKeys: VisitorKeys,
): boolean {
  if (!isTestedLoop(loop)) {
    return false;
  }
  const nodes = nodesPerPass(call, loop, visitorKeys);
  const names = resultNames(call, nodes, visitorKeys);
  const holders = [...cursorHolders(call, visitorKeys)].filter(
    (holder) =>
      endsOnHolder(loop, holder, { nodes, visitorKeys }) &&
      nodes
        .flatMap((node) => valuesGiven(node, holder))
        .some((value) => derivesFrom(value, { call, names }, visitorKeys)),
  );
  return (
    holders.length > 0 &&
    !takesPicked(argumentsOf(call), declaredBindings(nodes), { picks: picksItem, visitorKeys })
  );
}
