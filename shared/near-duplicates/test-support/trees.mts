import { NONE, make } from '../tree/nodes.mts';
import type { TreeNode } from '../tree/tree-types.mts';

export function identifier(value: string, binding: 'bound' | 'free' = 'free'): TreeNode {
  return make('name', [], { binding, value, text: value });
}

export function memberOf(owner: TreeNode, value: string): TreeNode {
  return make('member', [owner], { value });
}

export function callOf(callee: TreeNode, ...argumentsList: TreeNode[]): TreeNode {
  return make('call', [callee, ...argumentsList]);
}

export function lambdaOver(parameter: string, body: TreeNode): TreeNode {
  const bound = make('parameter', [NONE, identifier(parameter, 'bound')]);
  return make('lambda', [make('parameters', [bound]), make('block', [make('return', [body])])]);
}

export function booleanOf(value: 'true' | 'false'): TreeNode {
  return make('literal', [], { literal: 'boolean', value });
}

export function outline(node: TreeNode | undefined): string {
  if (node === undefined) {
    return 'missing';
  }
  const label = node.value === undefined ? node.kind : `${node.kind}:${node.value}`;
  return node.children.length === 0 ? label : `${label}(${node.children.map(outline).join(',')})`;
}
