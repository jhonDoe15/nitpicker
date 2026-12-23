import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  findVariable,
  isFunctionNode,
  type SourceContext,
} from '../../analysis/constant-resolution.mts';
import { functionInScope, importedFunction } from '../../analysis/imported/declarations.mts';
import { ancestorsOf, contains } from '../../typed/node-views.mts';
import { ts } from '../../typed/typescript-views.mts';
import { guardsCallback } from './guarding-wrappers.mts';

type Context = SourceContext & { readonly filename: string };
type FunctionNode =
  TSESTree.ArrowFunctionExpression | TSESTree.FunctionExpression | TSESTree.FunctionDeclaration;

function enclosingFunction(node: TSESTree.Node): FunctionNode | undefined {
  return ancestorsOf(node).find(isFunctionNode);
}

function wrapperOf(context: Context, callee: TSESTree.Node) {
  if (callee.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const source = ts.createSourceFile(
    context.filename,
    context.sourceCode.text,
    ts.ScriptTarget.Latest,
    true,
  );
  return (
    importedFunction(context, callee) ?? functionInScope(source, context.filename, callee.name)
  );
}

function passedToGuard(context: Context, run: FunctionNode): boolean {
  const call = run.parent;
  if (run.async || call?.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const index = call.arguments.indexOf(run as TSESTree.CallExpressionArgument);
  const wrapper = index < 0 ? undefined : wrapperOf(context, call.callee);
  return wrapper !== undefined && guardsCallback(wrapper, index);
}

function isCaughtCall(call: TSESTree.CallExpression, async: boolean): boolean {
  if (async && call.parent.type !== AST_NODE_TYPES.AwaitExpression) {
    return false;
  }
  for (const ancestor of ancestorsOf(call)) {
    if (isFunctionNode(ancestor)) {
      return false;
    }
    if (
      ancestor.type === AST_NODE_TYPES.TryStatement &&
      ancestor.handler !== null &&
      contains(ancestor.block, call)
    ) {
      return true;
    }
  }
  return false;
}

function declaredName(run: FunctionNode): TSESTree.Identifier | undefined {
  if (run.type === AST_NODE_TYPES.FunctionDeclaration) {
    return run.parent?.type === AST_NODE_TYPES.Program ? (run.id ?? undefined) : undefined;
  }
  const declarator = run.parent;
  if (
    declarator?.type !== AST_NODE_TYPES.VariableDeclarator ||
    declarator.id.type !== AST_NODE_TYPES.Identifier ||
    declarator.parent.kind !== 'const' ||
    declarator.parent.parent?.type !== AST_NODE_TYPES.Program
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
      : (findVariable(context, name, name.name)?.references ?? []).filter(
          (reference) => !reference.init,
        );
  return (
    references.length > 0 &&
    references.every(({ identifier }) => {
      const use = identifier as TSESTree.Node;
      const call = use.parent;
      return (
        call?.type === AST_NODE_TYPES.CallExpression &&
        call.callee === use &&
        isCaughtCall(call, run.async)
      );
    })
  );
}

export function isGuardedByCallers(context: Context, node: TSESTree.Node): boolean {
  const run = enclosingFunction(node);
  return run !== undefined && (passedToGuard(context, run) || onlyCalledGuarded(context, run));
}
