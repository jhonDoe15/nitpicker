import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../../../analysis/ancestry/ancestry.mts';

type StatementList =
  TSESTree.BlockStatement | TSESTree.Program | TSESTree.StaticBlock | TSESTree.TSModuleBlock;

const STATEMENT_LISTS = new Set<string>([
  AST_NODE_TYPES.BlockStatement,
  AST_NODE_TYPES.Program,
  AST_NODE_TYPES.StaticBlock,
  AST_NODE_TYPES.TSModuleBlock,
]);

function isStatementList(node: TSESTree.Node | undefined): node is StatementList {
  return STATEMENT_LISTS.has(node?.type ?? '');
}

export function statementsOf(parent: TSESTree.Node | undefined): readonly TSESTree.Statement[] {
  if (parent?.type === AST_NODE_TYPES.SwitchCase) {
    return parent.consequent;
  }
  return isStatementList(parent) ? parent.body : [];
}

export function statementsBefore(node: TSESTree.Node): readonly TSESTree.Statement[] {
  return [node, ...ancestorsOf(node)].flatMap((step) => {
    const siblings = statementsOf(step.parent);
    const at = siblings.findIndex((sibling) => sibling === step);
    return siblings.slice(0, Math.max(at, 0));
  });
}
