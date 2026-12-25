import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { stringValue } from '../../../analysis/constant-resolution.mts';
import { declarationOf, valueAt, type Place } from '../../../analysis/imported/source-modules.mts';
import {
  callName,
  memberName,
  staticKey,
  unwrapped,
  type Context,
} from '../../../security/security-values.mts';
import { nameOf, type FileContext } from '../../../typed/node-views.mts';
import { chainOf } from '../../../../../../../../shared/traversal.mts';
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

function isNamed(node: MaybeNode): boolean {
  return node?.type === AST_NODE_TYPES.Identifier || node?.type === AST_NODE_TYPES.MemberExpression;
}

function listedValue(object: MaybeNode, name: string | undefined): MaybeNode {
  if (object?.type !== AST_NODE_TYPES.ObjectExpression) {
    return undefined;
  }
  const last = object.properties.findLast(
    (property) => property.type === AST_NODE_TYPES.SpreadElement || staticKey(property) === name,
  );
  return last?.type === AST_NODE_TYPES.Property ? unwrapped(last.value) : undefined;
}

function listedPlace(module: FileContext, member: TSESTree.MemberExpression): Place | undefined {
  const owner = valueAt(module, unwrapped(member.object));
  const listed = listedValue(unwrapped(owner?.node), memberName(member));
  return owner !== undefined && listed !== undefined && isNamed(listed)
    ? { module: owner.module, node: listed }
    : undefined;
}

export function tablePlace(module: FileContext, node: TSESTree.Node): Place {
  const listed =
    node.type === AST_NODE_TYPES.MemberExpression ? listedPlace(module, node) : undefined;
  return listed ?? { module, node };
}

export function declaredLabel(module: FileContext, node: TSESTree.Node): string {
  const place = tablePlace(module, node);
  const found = isNamed(place.node) ? declarationOf(place.module, place.node) : undefined;
  if (found === undefined || 'package' in found) {
    return module.sourceCode.getText(node);
  }
  const declared = 'definition' in found ? found.definition.name : found.node;
  return `${found.module.filename}:${String(declared.range[0])}`;
}

export function tableLabel(context: Context, node: MaybeNode): string | undefined {
  const target = unwrapped(node);
  const text = stringValue(target);
  if (text !== undefined) {
    return text.trim().split(/\s+/u).at(-1);
  }
  return target !== undefined && isNamed(target) ? declaredLabel(context, target) : undefined;
}

export function queriedNode(steps: readonly Step[], root: MaybeNode): MaybeNode {
  const step = steps.find(({ name }) => TABLE_STEPS.has(name));
  const table = root?.type === AST_NODE_TYPES.CallExpression ? root.arguments[0] : undefined;
  return step === undefined ? table : step.call.arguments[0];
}
