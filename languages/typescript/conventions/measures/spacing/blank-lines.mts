import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { fieldOf } from '../../../../../shared/values/readers.mts';
import { spacingSites } from '../../../preset/eslint-plugin/rules/spacing/spacing-sites.mts';
import { parseProgram, withParents } from '../parsing/estree-program.mts';
import { winner } from '../../typed/measure-views.mts';

const STATEMENT_LISTS = new Set<string>([
  AST_NODE_TYPES.BlockStatement,
  AST_NODE_TYPES.StaticBlock,
  AST_NODE_TYPES.SwitchCase,
]);

const PADDED = 'padded';

export const BLANK_LINES_CONVENTION = {
  id: 'typescript.blankLines',
  label: 'Blank lines at structural boundaries',
  options: [PADDED, 'compact'],
  optionLabels: {
    padded: 'a blank line between declarations, around multi-line bindings, before control flow',
    compact: 'no blank line required',
  },
  fallback: PADDED,
  files: ['**/*.{ts,mts,cts,js,mjs,cjs}'],
  scope: 'layout',
  measure: blankLineStyle,
};

export function readableSpacingLevel(conventions: object = {}): 'error' | 'off' {
  const choice = fieldOf(conventions, BLANK_LINES_CONVENTION.id) ?? BLANK_LINES_CONVENTION.fallback;
  return choice === PADDED ? 'error' : 'off';
}

function statementsOf(node: TSESTree.Node): readonly TSESTree.Node[] {
  if (node.type === AST_NODE_TYPES.SwitchCase) {
    return node.consequent;
  }
  return node.type === AST_NODE_TYPES.BlockStatement || node.type === AST_NODE_TYPES.StaticBlock
    ? node.body
    : [];
}

function blankLineStyle(text: string, file: string): string | undefined {
  const parsed = /\.d\.[cm]?ts$/u.test(file) ? undefined : parseProgram(text, file);
  if (parsed?.ast === undefined) {
    return undefined;
  }
  const source = { lines: text.split(/\r?\n/u), comments: parsed.ast.comments ?? [] };
  const lists = withParents(parsed).filter((node) => STATEMENT_LISTS.has(node.type));
  const sites = [
    ...spacingSites(source, parsed.ast.body, true),
    ...lists.flatMap((node) => spacingSites(source, statementsOf(node), false)),
  ];
  const padded = sites.filter(({ blank }) => blank).length;
  return winner({ [PADDED]: padded, compact: sites.length - padded });
}
