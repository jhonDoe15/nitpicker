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
  const order = [node];
  for (const current of order) {
    for (const child of current.children) {
      order.push(child);
    }
  }
  const texts = new Map<TreeNode, string>();
  for (const current of order.toReversed()) {
    const label = current.value === undefined ? current.kind : `${current.kind}:${current.value}`;
    const inner = current.children.map((child) => texts.get(child) ?? '').join(',');
    texts.set(current, current.children.length === 0 ? label : `${label}(${inner})`);
  }
  return texts.get(node) ?? 'missing';
}
