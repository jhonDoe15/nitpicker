import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { ancestorsOf } from '../../rules/analysis/ancestry/ancestry.mts';

const RESTORING_HOOKS = new Set(['afterEach', 'afterAll', 'after', 'onTestFinished']);
const RESTORE_CALL_HOOKS = new Set([...RESTORING_HOOKS, 'beforeEach']);
export const FILE_ISOLATED_CLOCKS: ReadonlySet<string> = new Set(['vitest', 'jest']);
const FUNCTION_TYPES: ReadonlySet<string> = new Set([
  AST_NODE_TYPES.FunctionDeclaration,
  AST_NODE_TYPES.FunctionExpression,
  AST_NODE_TYPES.ArrowFunctionExpression,
]);

function isRestoringHook(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.CallExpression &&
    node.callee.type === AST_NODE_TYPES.Identifier &&
    RESTORING_HOOKS.has(node.callee.name)
  );
}

export function isRestoreCallHook(node: TSESTree.Node): boolean {
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const { callee } = node;
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return RESTORE_CALL_HOOKS.has(callee.name);
  }
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    RESTORE_CALL_HOOKS.has(callee.property.name)
  );
}

export function isModuleLevel(node: TSESTree.Node): boolean {
  return !ancestorsOf(node).some((ancestor) => FUNCTION_TYPES.has(ancestor.type));
}

function isRootHookMethod(node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.Property &&
    node.key.type === AST_NODE_TYPES.Identifier &&
    RESTORING_HOOKS.has(node.key.name) &&
    node.parent.type === AST_NODE_TYPES.ObjectExpression
  );
}

export function isRestoredByHookOrFinally(call: TSESTree.Node): boolean {
  return ancestorsOf(call).some(
    (ancestor) =>
      isRestoringHook(ancestor) ||
      isRootHookMethod(ancestor) ||
      (ancestor.type === AST_NODE_TYPES.TryStatement &&
        ancestor.finalizer !== null &&
        ancestor.finalizer.range[0] <= call.range[0]),
  );
}

export function isRestoreCall(call: TSESTree.Node): boolean {
  return (
    isRestoredByHookOrFinally(call) ||
    ancestorsOf(call).some((ancestor) => isRestoreCallHook(ancestor))
  );
}
