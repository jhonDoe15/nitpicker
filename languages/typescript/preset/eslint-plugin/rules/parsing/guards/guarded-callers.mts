import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
  isFunctionNode,
  referencesOf,
  type SourceContext,
} from '../../analysis/constant-resolution.mts';
import { functionInScope, importedFunction } from '../../analysis/imported/declarations.mts';
import { functionBinding, nodeChildren } from '../../typed/node-views.mts';
import { ancestorsOf, contains } from '../../analysis/ancestry/ancestry.mts';
import { depthFirst } from '../../../../../../../shared/traversal.mts';
import { ts } from '../../typed/typescript-views.mts';
import { guardsCallback } from './guarding-wrappers.mts';

type Context = SourceContext & { readonly filename: string };
const { ScopeType } = TSESLint.Scope;

type FunctionNode =
  TSESTree.ArrowFunctionExpression | TSESTree.FunctionExpression | TSESTree.FunctionDeclaration;

function enclosingFunction(node: TSESTree.Node): FunctionNode | undefined {
  return ancestorsOf(node).find(isFunctionNode);
}

function isModuleLevel(context: Context, callee: TSESTree.Identifier): boolean {
  const scope = findVariable(context, callee, callee.name)?.scope.type;
  return scope === ScopeType.module || scope === ScopeType.global;
}

function wrapperOf(context: Context, callee: TSESTree.Node) {
  if (callee.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const imported = importedFunction(context, callee);
  if (imported !== undefined || !isModuleLevel(context, callee)) {
    return imported;
  }
  const source = ts.createSourceFile(
    context.filename,
    context.sourceCode.text,
    ts.ScriptTarget.Latest,
    true,
  );
  return functionInScope(source, context.filename, callee.name);
}

function passedToGuard(context: Context, run: FunctionNode): boolean {
  const call = run.parent;
  if (run.async || call.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const index = call.arguments.findIndex((argument) => argument === run);
  const wrapper = index < 0 ? undefined : wrapperOf(context, call.callee);
  return wrapper !== undefined && guardsCallback(wrapper, index);
}

function rethrows(handler: TSESTree.CatchClause): boolean {
  return [...depthFirst<TSESTree.Node>(handler, nodeChildren)].some(
    (node) => node.type === AST_NODE_TYPES.ThrowStatement,
  );
}

function catches(statement: TSESTree.Node, call: TSESTree.CallExpression): boolean {
  return (
    statement.type === AST_NODE_TYPES.TryStatement &&
    statement.handler !== null &&
    !rethrows(statement.handler) &&
    contains(statement.block, call)
  );
}

function isCaughtCall(call: TSESTree.CallExpression, async: boolean): boolean {
  if (async && call.parent.type !== AST_NODE_TYPES.AwaitExpression) {
    return false;
  }
  const deciding = ancestorsOf(call).find(
    (ancestor) => isFunctionNode(ancestor) || catches(ancestor, call),
  );
  return deciding !== undefined && !isFunctionNode(deciding);
}

function declaredName(run: FunctionNode): TSESTree.Identifier | undefined {
  if (run.type === AST_NODE_TYPES.FunctionDeclaration) {
    return run.parent.type === AST_NODE_TYPES.Program ? functionBinding(run) : undefined;
  }
  const declarator = run.parent;
  if (
    declarator.type !== AST_NODE_TYPES.VariableDeclarator ||
    declarator.id.type !== AST_NODE_TYPES.Identifier ||
    declarator.parent.kind !== 'const' ||
    declarator.parent.parent.type !== AST_NODE_TYPES.Program
  ) {
    return undefined;
  }
  return declarator.id;
}

function onlyCalledGuarded(context: Context, run: FunctionNode): boolean {
  const name = declaredName(run);
  const references: readonly TSESLint.Scope.Reference[] =
    name === undefined || run.generator
      ? []
      : referencesOf(context, name, name.name).filter((reference) => !reference.init);
  return (
    references.length > 0 &&
    references.every(({ identifier }) => {
      const call = identifier.parent;
      return (
        call.type === AST_NODE_TYPES.CallExpression &&
        call.callee === identifier &&
        isCaughtCall(call, run.async)
      );
    })
  );
}

export function isGuardedByCallers(context: Context, node: TSESTree.Node): boolean {
  const run = enclosingFunction(node);
  return run !== undefined && (passedToGuard(context, run) || onlyCalledGuarded(context, run));
}
