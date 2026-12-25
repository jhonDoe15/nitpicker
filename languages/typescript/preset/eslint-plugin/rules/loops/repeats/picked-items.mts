import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isFunction } from '../../typed/syntax-views.mts';
import { descendants, type VisitorKeys } from '../shapes/loop-shapes.mts';
import { isConsumingCall, isReference, patternNames } from './loop-names.mts';

type Picking = {
  readonly picks: (node: TSESTree.Node) => boolean;
  readonly visitorKeys: VisitorKeys;
};
export type Binding = { readonly target: TSESTree.Node; readonly value: TSESTree.Node };

export function declaredBindings(nodes: readonly TSESTree.Node[]): Binding[] {
  return nodes
    .filter((node) => node.type === AST_NODE_TYPES.VariableDeclarator)
    .flatMap(({ id, init }) => (init === null ? [] : [{ target: id, value: init }]));
}

export function assignedBindings(nodes: readonly TSESTree.Node[]): Binding[] {
  return nodes
    .filter((node) => node.type === AST_NODE_TYPES.AssignmentExpression)
    .map(({ left, right }) => ({ target: left, value: right }));
}

export function picksItem(node: TSESTree.Node): boolean {
  const indexed =
    node.type === AST_NODE_TYPES.MemberExpression &&
    node.computed &&
    !(node.property.type === AST_NODE_TYPES.Literal && typeof node.property.value === 'string');
  return indexed || isConsumingCall(node);
}

function reads(
  value: TSESTree.Node,
  names: ReadonlySet<string>,
  { picks, visitorKeys }: Picking,
): boolean {
  return descendants(value, visitorKeys, isFunction).some(
    (node) => picks(node) || (isReference(node) && names.has(node.name)),
  );
}

export function takesPicked(
  inputs: readonly TSESTree.Node[],
  bindings: readonly Binding[],
  picking: Picking,
): boolean {
  const picked = bindings.reduce<ReadonlySet<string>>(
    (names, { target, value }) =>
      reads(value, names, picking) ? new Set([...names, ...patternNames(target)]) : names,
    new Set(),
  );
  return inputs.some((input) => reads(input, picked, picking));
}
