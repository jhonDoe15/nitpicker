import { lastOf } from '../../../lists/lists.mts';
import { nodesOf } from '../../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../../near-duplicates/tree/tree-types.mts';

const TYPE_ARGUMENTS = /<.*>|\?$/gu;

export function simpleName(qualified: string): string {
  const plain = qualified.replaceAll(TYPE_ARGUMENTS, '');
  return plain.slice(plain.search(/[^.$]*$/u));
}

function namesType({ children }: TreeNode, owner: string): boolean {
  return children.some(({ kind, value = '' }) => kind === 'type' && simpleName(value) === owner);
}

function isCast(node: TreeNode | undefined, owner: string): boolean {
  const cast = node?.kind === 'binary' && node.value === '?:' ? node.children[0] : node;
  return cast?.kind === 'expression' && namesType(cast, owner);
}

export function isArgumentAs(owner: string, holder: TreeNode, method: TreeNode): boolean {
  if (holder.kind !== 'name') {
    return isCast(holder, owner);
  }
  return (
    holder.binding === 'bound' &&
    nodesOf(method).some(
      (node) =>
        node.children.some(({ kind, value }) => kind === 'name' && value === holder.value) &&
        (namesType(node, owner) || (node.kind === 'declare' && isCast(node.children[2], owner))),
    )
  );
}

function qualifiedName(node: TreeNode): string | undefined {
  const parts = [node];
  for (const { kind, children } of parts) {
    for (const holder of kind === 'member' ? children.slice(0, 1) : []) {
      parts.push(holder);
    }
  }
  const root = lastOf(parts, node);
  const isFree = (root.kind === 'name' && root.binding !== 'bound') || root.kind === 'type';
  const names = parts.map(({ value }) => value).filter((value) => value !== undefined);
  return isFree && names.length === parts.length ? names.reverse().join('.') : undefined;
}

export function sameLibraryType(left: TreeNode, right: TreeNode): boolean {
  const name = qualifiedName(left);
  return name !== undefined && name === qualifiedName(right);
}
