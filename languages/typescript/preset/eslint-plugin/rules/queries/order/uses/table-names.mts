import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { stringValue } from '../../../analysis/constant-resolution.mts';
import {
  callName,
  memberName,
  unwrapped,
  type Context,
} from '../../../security/security-values.mts';
import { chainOf, nameOf } from '../../../typed/node-views.mts';
import type { Step } from '../../query-chains.mts';

type MaybeNode = TSESTree.Node | undefined;

const TABLE_STEPS = new Set<string | undefined>(['selectFrom', 'from', 'createQueryBuilder']);
const REPOSITORY_CALLS = new Set<string | undefined>([
  'getRepository',
  'getTreeRepository',
  'withRepository',
]);

function madeFrom(call: TSESTree.CallExpression): TSESTree.Node | undefined {
  return unwrapped(call.arguments.at(REPOSITORY_CALLS.has(callName(call)) ? -1 : 0));
}

export function repositoryOf(node: TSESTree.Node): TSESTree.Node | undefined {
  const target = unwrapped(node);
  return target.type === AST_NODE_TYPES.CallExpression && REPOSITORY_CALLS.has(callName(target))
    ? target
    : undefined;
}

export function tableName(node: MaybeNode): string | undefined {
  const target = chainOf<TSESTree.Node>(unwrapped(node), (current) =>
    current.type === AST_NODE_TYPES.CallExpression ? madeFrom(current) : undefined,
  ).at(-1);
  const text = stringValue(target);
  if (text !== undefined) {
    return text.trim().split(/\s/u, 1).join('').split('.').at(-1);
  }
  return target?.type === AST_NODE_TYPES.MemberExpression ? memberName(target) : nameOf(target);
}

export function queriedTable(steps: readonly Step[], root: MaybeNode): string | undefined {
  const step = steps.find(({ name }) => TABLE_STEPS.has(name));
  if (step === undefined) {
    return tableName(root);
  }
  return tableName(step.name === 'createQueryBuilder' ? step.object : step.call.arguments[0]);
}

export function tableLabel(context: Context, node: MaybeNode): string | undefined {
  const target = unwrapped(node);
  const text = stringValue(target);
  if (text !== undefined) {
    return text.trim().split(/\s+/u).at(-1);
  }
  return target?.type === AST_NODE_TYPES.Identifier ||
    target?.type === AST_NODE_TYPES.MemberExpression
    ? context.sourceCode.getText(target)
    : undefined;
}

export function queriedLabel(
  context: Context,
  steps: readonly Step[],
  root: MaybeNode,
): string | undefined {
  const step = steps.find(({ name }) => TABLE_STEPS.has(name));
  const named = step?.call.arguments[0];
  const table = root?.type === AST_NODE_TYPES.CallExpression ? root.arguments[0] : undefined;
  return tableLabel(context, step === undefined ? table : named);
}
