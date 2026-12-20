import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { spacingSites } from '../../../preset/eslint-plugin/rules/spacing/spacing-sites.mts';
import { parseProgram, withParents } from '../parsing/estree-program.mts';

function statementsOf(node: TSESTree.Node): readonly TSESTree.Node[] {
  if (node.type === AST_NODE_TYPES.SwitchCase) {
    return node.consequent;
  }
  if (node.type === AST_NODE_TYPES.BlockStatement || node.type === AST_NODE_TYPES.StaticBlock) {
    return node.body;
  }
  return [];
}

function commentsOf({ comments }: TSESTree.Program): readonly TSESTree.Comment[] {
  return Object.assign<TSESTree.Comment[], TSESTree.Comment[] | undefined>([], comments);
}

export function estreeSites(text: string, file: string): { boundary: string; blank: boolean }[] {
  const parsed = /\.d\.[cm]?ts$/u.test(file) ? undefined : parseProgram(text, file);
  if (parsed?.ast === undefined) {
    return [];
  }
  const source = { lines: text.split(/\r?\n/u), comments: commentsOf(parsed.ast) };
  return [
    ...spacingSites(source, parsed.ast.body, true),
    ...withParents(parsed).flatMap((node) => spacingSites(source, statementsOf(node), false)),
  ].map(({ boundary, blank }) => ({ boundary, blank }));
}
