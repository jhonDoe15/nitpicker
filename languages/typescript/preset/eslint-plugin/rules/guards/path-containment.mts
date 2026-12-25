import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode } from '../analysis/constant-resolution.mts';
import { ancestorsOf, variableNamed } from '../analysis/ancestry/ancestry.mts';
import { unwrapOf } from '../typed/syntax-views.mts';
import { CONTAINMENT_WRAPPERS } from './containment/bases/base-paths.mts';
import {
  INSIDE,
  proves,
  type Check,
  type ContainmentScope,
} from './containment/containment-tests.mts';
import { exitsWhenOutside, statementsIn } from './containment/checked-statements.mts';
import { isCheckedOnceResolved } from './containment/resolved-paths.mts';

export { CONTAINMENT_WRAPPERS } from './containment/bases/base-paths.mts';
export { type ContainmentScope } from './containment/containment-tests.mts';

type Node = TSESTree.Node;
function checksBefore(check: Check, statements: readonly Node[], child: Node): boolean {
  const earlier = statements.slice(0, Math.max(statements.indexOf(child), 0));
  return earlier.some((statement) => exitsWhenOutside(check, statement));
}

function guards(check: Check, node: Node, child: Node): boolean {
  if (node.type === AST_NODE_TYPES.IfStatement && node.consequent === child) {
    return proves(check, node.test, INSIDE);
  }
  const statements = statementsIn(node);
  return statements !== undefined && checksBefore(check, statements, child);
}

export function isContained(
  scope: ContainmentScope,
  sink: TSESTree.CallExpression,
  argument: Node,
): boolean {
  if (isCheckedOnceResolved(scope, sink, argument)) {
    return true;
  }
  const target = unwrapOf(argument, CONTAINMENT_WRAPPERS);
  const variable =
    target.type === AST_NODE_TYPES.Identifier ? variableNamed(scope.sourceCode, target) : undefined;
  if (variable === undefined) {
    return false;
  }
  const path = [sink, ...ancestorsOf(sink)];
  const ownerIndex = path.findIndex(isFunctionNode);
  const within = ownerIndex === -1 ? path : path.slice(0, ownerIndex + 1);
  const check = { ...scope, variable };
  return within.some((node, index) => {
    const child = within[index - 1];
    return child !== undefined && guards(check, node, child);
  });
}
