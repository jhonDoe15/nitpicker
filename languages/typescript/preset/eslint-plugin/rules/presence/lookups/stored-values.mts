import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../typed/node-views.mts';
import { depthFirst } from '../../../../../../../shared/traversal.mts';
import { syntaxChildren } from '../../decided/syntax.mts';
import { unwrap } from './map-lookups.mts';

const NON_EMPTY_CALLS = new Set([
  'emitFile',
  'randomUUID',
  'uuid',
  'nanoid',
  'createHash',
  'digest',
  'hash',
  'toISOString',
  'stringify',
]);

function isNonEmptyText(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.TemplateLiteral
    ? node.quasis.some((quasi) => quasi.value.cooked !== '')
    : node.type === AST_NODE_TYPES.Literal && typeof node.value === 'string' && node.value !== '';
}

function isNonZeroNumber(node: TSESTree.Node): boolean {
  return node.type === AST_NODE_TYPES.Literal && typeof node.value === 'number' && node.value !== 0;
}

function isNonEmptyCall(call: TSESTree.CallExpression): boolean {
  const callee =
    call.callee.type === AST_NODE_TYPES.MemberExpression ? call.callee.property : call.callee;
  return NON_EMPTY_CALLS.has(nameOf(callee) ?? '');
}

function isNonEmptyLeaf(target: TSESTree.Node): boolean {
  if (target.type === AST_NODE_TYPES.BinaryExpression) {
    return target.operator === '+' && (isNonEmptyText(target.left) || isNonEmptyText(target.right));
  }
  if (target.type === AST_NODE_TYPES.CallExpression) {
    return isNonEmptyCall(target);
  }
  return isNonEmptyText(target) || isNonZeroNumber(target);
}

function isNonEmpty(node: TSESTree.Node): boolean {
  const pending = [node];
  for (const item of pending) {
    const target = unwrap(item);
    if (target.type === AST_NODE_TYPES.ConditionalExpression) {
      pending.push(target.consequent, target.alternate);
    } else if (!isNonEmptyLeaf(target)) {
      return false;
    }
  }
  return true;
}

function assignedTo(name: string, region: readonly TSESTree.Node[]): TSESTree.Node[] {
  return region
    .flatMap((root) => [...depthFirst<TSESTree.Node>(root, syntaxChildren)])
    .flatMap((node) =>
      node.type === AST_NODE_TYPES.AssignmentExpression &&
      node.operator === '=' &&
      node.left.type === AST_NODE_TYPES.Identifier &&
      node.left.name === name
        ? [node.right]
        : [],
    );
}

function possibleValues(value: TSESTree.Node, region: readonly TSESTree.Node[]): TSESTree.Node[] {
  const target = unwrap(value);
  const assigned = target.type === AST_NODE_TYPES.Identifier ? assignedTo(target.name, region) : [];
  return assigned.length > 0 ? assigned : [target];
}

export function onlyStoresNonEmpty(
  stores: readonly TSESTree.CallExpression[],
  region: readonly TSESTree.Node[],
): boolean {
  const values = stores.map((call) => call.arguments[1]);
  return (
    values.length > 0 &&
    values.every(
      (value) =>
        value !== undefined &&
        value.type !== AST_NODE_TYPES.SpreadElement &&
        possibleValues(value, region).every(isNonEmpty),
    )
  );
}
