import type { TSESTree } from '@typescript-eslint/utils';

type NodeOfKind<Kind extends string> = TSESTree.Node extends infer Candidate
  ? Candidate extends { readonly type: infer Type extends string }
    ? `${Type}` extends Kind
      ? Candidate
      : never
    : never
  : never;

type MaybeNode =
  | TSESTree.Node
  | TSESTree.ExportNamedDeclaration['declaration']
  | TSESTree.JSXAttribute['value']
  | undefined;

type NodeKind = TSESTree.Node['type'];

export function hasKind<Kind extends `${NodeKind}`>(
  node: MaybeNode,
  kind: Kind,
): node is NodeOfKind<Kind> {
  if (node === undefined || node === null) {
    return false;
  }
  const type: string = node.type;
  return type === kind;
}
