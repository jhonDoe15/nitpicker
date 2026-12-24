import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, type SourceContext } from '../../../analysis/constant-resolution.mts';
import { memberName } from '../../../analysis/test-code-analysis.mts';

const PROCESS_MODULES = new Set(['child_process', 'node:child_process']);
const STARTERS = new Set(['execFile', 'fork', 'spawn']);

function importOf(context: SourceContext, node: TSESTree.Identifier) {
  const definition = findVariable(context, node, node.name)?.defs[0];
  const declaration = definition?.parent;
  return declaration?.type === AST_NODE_TYPES.ImportDeclaration &&
    PROCESS_MODULES.has(declaration.source.value)
    ? definition?.node
    : undefined;
}

function isStarter(context: SourceContext, callee: TSESTree.Node): boolean {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    const specifier = importOf(context, callee);
    return (
      specifier?.type === AST_NODE_TYPES.ImportSpecifier &&
      specifier.imported.type === AST_NODE_TYPES.Identifier &&
      STARTERS.has(specifier.imported.name)
    );
  }
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    STARTERS.has(String(memberName(callee))) &&
    importOf(context, callee.object) !== undefined
  );
}

export function isStartedProcess(context: SourceContext, node: TSESTree.Node): boolean {
  if (node.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const declarator = findVariable(context, node, node.name)?.defs[0]?.node;
  return (
    declarator?.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.parent.kind === 'const' &&
    declarator.init?.type === AST_NODE_TYPES.CallExpression &&
    isStarter(context, declarator.init.callee)
  );
}
