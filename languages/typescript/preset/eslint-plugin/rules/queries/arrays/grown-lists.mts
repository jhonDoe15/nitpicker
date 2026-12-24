import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { isFunctionNode, referencesOf } from '../../analysis/constant-resolution.mts';
import { callName, memberName, type Context } from '../../security/security-values.mts';
import { ancestorsOf } from '../../typed/node-views.mts';
import { nextStep } from '../query-chains.mts';
import { outerOf } from '../result-uses.mts';

const GROWING = new Set<string | undefined>(['add', 'push', 'splice', 'unshift']);
const REMOVED_ONLY = 2;
const REPEATING = new Set<string>([
  AST_NODE_TYPES.DoWhileStatement,
  AST_NODE_TYPES.ForInStatement,
  AST_NODE_TYPES.ForStatement,
  AST_NODE_TYPES.WhileStatement,
]);

export type Growth = {
  readonly added: readonly TSESTree.Node[];
  readonly isUnlimited: boolean;
};

function growingCall(identifier: TSESTree.Node): TSESTree.CallExpression | undefined {
  const member = outerOf(identifier).parent;
  return member?.type === AST_NODE_TYPES.MemberExpression && GROWING.has(memberName(member))
    ? nextStep(identifier)
    : undefined;
}

function addsItems(call: TSESTree.CallExpression): boolean {
  return callName(call) !== 'splice' || call.arguments.length > REMOVED_ONLY;
}

function repeats(node: TSESTree.Node): boolean {
  return REPEATING.has(node.type) || isFunctionNode(node);
}

function growthOf(
  declared: TSESTree.Node,
  { identifier }: TSESLint.Scope.Reference,
): Growth | undefined {
  const call = growingCall(identifier);
  if (call === undefined || !addsItems(call)) {
    return undefined;
  }
  const outside = ancestorsOf(declared);
  const around = ancestorsOf(call).filter((ancestor) => !outside.includes(ancestor));
  const spreads = call.arguments.filter(
    (argument) => argument.type === AST_NODE_TYPES.SpreadElement,
  );
  const loops = around.filter((ancestor) => ancestor.type === AST_NODE_TYPES.ForOfStatement);
  return {
    added: [...spreads.map(({ argument }) => argument), ...loops.map(({ right }) => right)],
    isUnlimited: around.some(repeats),
  };
}

/** What `push`, `unshift`, `splice` and a set's `add` put into the list that `name` holds. */
export function growthsOf(context: Context, name: TSESTree.Identifier): readonly Growth[] {
  const references = referencesOf(context, name, name.name);
  const declared = references.find(({ init }) => init === true)?.identifier ?? name;
  return references
    .map((reference) => growthOf(declared, reference))
    .filter((growth) => growth !== undefined);
}
