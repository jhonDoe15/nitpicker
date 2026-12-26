import { nodesOf } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';

const COMPARED = new Set<string | undefined>(['==', '!=', '===', '!==']);
const DECORATION = /^.*#|^\?\.|\(\)$/gu;

type Read = { readonly isOther: boolean; readonly names: readonly string[] };

function operandsOf({ kind, value, children }: TreeNode): readonly TreeNode[] {
  if (kind === 'binary') {
    return COMPARED.has(value) ? children : [];
  }
  const [callee, ...given] = children;
  return kind === 'call' && callee !== undefined && given.length > 0
    ? [...callee.children, ...given]
    : [];
}

function plainName({ value = '' }: TreeNode): string {
  return value.replaceAll(DECORATION, '');
}

function readOf(operand: TreeNode): Read {
  const parts = nodesOf(operand).filter(({ kind }) => kind === 'member' || kind === 'name');
  const isOther = parts.some(({ kind, binding }) => kind === 'name' && binding === 'bound');
  const named = parts.filter(({ binding }) => binding !== 'bound');
  return { isOther, names: named.map(plainName) };
}

function isSameMember(comparison: TreeNode): boolean {
  const reads = operandsOf(comparison).map(readOf);
  const own = new Set(reads.filter(({ isOther }) => !isOther).flatMap(({ names }) => names));
  const other = reads.filter(({ isOther }) => isOther).flatMap(({ names }) => names);
  return own.size === 0 || other.every((name) => own.has(name));
}

export function readsSameMembers(tree: TreeNode): boolean {
  return nodesOf(tree).every(isSameMember);
}
