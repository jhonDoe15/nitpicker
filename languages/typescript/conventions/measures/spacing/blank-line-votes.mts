import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { spacingSites } from '../../../preset/eslint-plugin/rules/spacing/spacing-sites.mts';
import { parseProgram, withParents } from '../parsing/estree-program.mts';

const MIN_SITES = 3;
const PADDED_SHARE = 0.9;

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

export function blankLineVotes(text: string, file: string): string[] {
  const parsed = /\.d\.[cm]?ts$/u.test(file) ? undefined : parseProgram(text, file);
  if (parsed?.ast === undefined) {
    return [];
  }
  const source = { lines: text.split(/\r?\n/u), comments: commentsOf(parsed.ast) };
  const sites = [
    ...spacingSites(source, parsed.ast.body, true),
    ...withParents(parsed).flatMap((node) => spacingSites(source, statementsOf(node), false)),
  ];
  if (sites.length < MIN_SITES) {
    return [];
  }
  const padded = sites.filter(({ blank }) => blank).length;
  return [padded >= sites.length * PADDED_SHARE ? 'padded' : 'compact'];
}
