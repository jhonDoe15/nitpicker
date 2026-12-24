import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { memberName, unwrapped } from '../../security/security-values.mts';
import { nameOf } from '../../typed/node-views.mts';

type MaybeNode = TSESTree.Node | undefined;

const SIZE_KEEPING = new Set<string | undefined>([
  'map',
  'filter',
  'flatMap',
  'toSorted',
  'toReversed',
  'sort',
  'reverse',
]);

function keptSource(node: TSESTree.CallExpression): MaybeNode {
  const callee = unwrapped(node.callee);
  return callee.type === AST_NODE_TYPES.MemberExpression && SIZE_KEEPING.has(memberName(callee))
    ? unwrapped(callee.object)
    : undefined;
}

export function copiedSource(node: TSESTree.CallExpression): MaybeNode {
  const callee = unwrapped(node.callee);
  const source = unwrapped(node.arguments[0]);
  return callee.type === AST_NODE_TYPES.MemberExpression &&
    memberName(callee) === 'from' &&
    nameOf(unwrapped(callee.object)) === 'Array' &&
    source?.type !== AST_NODE_TYPES.ObjectExpression
    ? source
    : undefined;
}

function spreadSource(node: MaybeNode): MaybeNode {
  const elements = node?.type === AST_NODE_TYPES.ArrayExpression ? node.elements : [];
  const [only] = elements;
  return elements.length === 1 && only?.type === AST_NODE_TYPES.SpreadElement
    ? unwrapped(only.argument)
    : undefined;
}

function setSource(node: MaybeNode): MaybeNode {
  const set =
    node?.type === AST_NODE_TYPES.NewExpression &&
    node.callee.type === AST_NODE_TYPES.Identifier &&
    node.callee.name === 'Set'
      ? node
      : undefined;
  return set === undefined ? undefined : unwrapped(set.arguments[0]);
}

export function sameSizeSource(node: MaybeNode): MaybeNode {
  if (node?.type === AST_NODE_TYPES.CallExpression) {
    return keptSource(node) ?? copiedSource(node);
  }
  return spreadSource(node) ?? setSource(node);
}
