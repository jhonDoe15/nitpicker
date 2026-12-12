import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { isImport } from '../typed/node-views.mts';

export type Boundary =
  'afterBlock' | 'afterImports' | 'controlFlow' | 'declaration' | 'multilineBinding';

const DECLARATIONS = new Set<string>([
  AST_NODE_TYPES.ClassDeclaration,
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.TSDeclareFunction,
  AST_NODE_TYPES.TSEnumDeclaration,
  AST_NODE_TYPES.TSInterfaceDeclaration,
  AST_NODE_TYPES.TSModuleDeclaration,
  AST_NODE_TYPES.TSTypeAliasDeclaration,
  AST_NODE_TYPES.VariableDeclaration,
]);

const CONTROL_FLOW = new Set<string>([
  AST_NODE_TYPES.DoWhileStatement,
  AST_NODE_TYPES.ForInStatement,
  AST_NODE_TYPES.ForOfStatement,
  AST_NODE_TYPES.ForStatement,
  AST_NODE_TYPES.IfStatement,
  AST_NODE_TYPES.ReturnStatement,
  AST_NODE_TYPES.SwitchStatement,
  AST_NODE_TYPES.TryStatement,
  AST_NODE_TYPES.WhileStatement,
]);

const BLOCK_ENDED = new Set<string>([
  ...CONTROL_FLOW,
  AST_NODE_TYPES.BlockStatement,
  AST_NODE_TYPES.ClassDeclaration,
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.TSEnumDeclaration,
  AST_NODE_TYPES.TSInterfaceDeclaration,
  AST_NODE_TYPES.TSModuleDeclaration,
]);

const COMPACT = new Set<string>([
  AST_NODE_TYPES.TSTypeAliasDeclaration,
  AST_NODE_TYPES.VariableDeclaration,
]);

function inner(statement: TSESTree.Node): TSESTree.Node {
  const exported =
    statement.type === AST_NODE_TYPES.ExportNamedDeclaration ||
    statement.type === AST_NODE_TYPES.ExportDefaultDeclaration;
  return exported && statement.declaration !== null ? statement.declaration : statement;
}

function isMultiline(node: TSESTree.Node): boolean {
  return node.loc.start.line !== node.loc.end.line;
}

function isDeclaration(statement: TSESTree.Node): boolean {
  return DECLARATIONS.has(inner(statement).type);
}

function isCompact(statement: TSESTree.Node): boolean {
  return COMPACT.has(inner(statement).type) && !isMultiline(statement);
}

function functionName(statement: TSESTree.Node): string | undefined {
  const declared = inner(statement);
  const isFunction =
    declared.type === AST_NODE_TYPES.FunctionDeclaration ||
    declared.type === AST_NODE_TYPES.TSDeclareFunction;
  return isFunction ? declared.id?.name : undefined;
}

function isOverloadPair(previous: TSESTree.Node, next: TSESTree.Node): boolean {
  const name = functionName(previous);
  return (
    inner(previous).type === AST_NODE_TYPES.TSDeclareFunction &&
    name !== undefined &&
    functionName(next) === name
  );
}

function isMultilineBinding(statement: TSESTree.Node): boolean {
  return inner(statement).type === AST_NODE_TYPES.VariableDeclaration && isMultiline(statement);
}

function declarationBoundary(
  previous: TSESTree.Node,
  next: TSESTree.Node,
  commented: boolean,
): Boundary | undefined {
  const declared = isDeclaration(previous) || isDeclaration(next);
  const compact = isCompact(previous) && isCompact(next) && !commented;
  return declared && !compact && !isOverloadPair(previous, next) ? 'declaration' : undefined;
}

function topLevelBoundary(
  previous: TSESTree.Node,
  next: TSESTree.Node,
  commented: boolean,
): Boundary | undefined {
  if (isImport(previous) || isImport(next)) {
    return isImport(previous) && !isImport(next) ? 'afterImports' : undefined;
  }
  return declarationBoundary(previous, next, commented);
}

function flowBoundary(previous: TSESTree.Node, next: TSESTree.Node): Boundary | undefined {
  const guard = previous.type === AST_NODE_TYPES.IfStatement && !isMultiline(previous);
  if (CONTROL_FLOW.has(next.type) && !guard) {
    return 'controlFlow';
  }
  return BLOCK_ENDED.has(inner(previous).type) && isMultiline(previous) ? 'afterBlock' : undefined;
}

function nestedBoundary(previous: TSESTree.Node, next: TSESTree.Node): Boundary | undefined {
  if (isOverloadPair(previous, next)) {
    return undefined;
  }
  if (isMultilineBinding(previous) || isMultilineBinding(next)) {
    return 'multilineBinding';
  }
  return flowBoundary(previous, next);
}

export function boundaryBetween(
  previous: TSESTree.Node,
  next: TSESTree.Node,
  { topLevel, commented }: { readonly topLevel: boolean; readonly commented: boolean },
): Boundary | undefined {
  const top = topLevel ? topLevelBoundary(previous, next, commented) : undefined;
  if (top !== undefined || (topLevel && isImport(previous))) {
    return top;
  }
  return nestedBoundary(previous, next);
}
