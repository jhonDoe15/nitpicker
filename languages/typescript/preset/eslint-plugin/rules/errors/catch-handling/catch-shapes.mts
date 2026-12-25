import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { chainEnd } from '../../lifecycles/scope/close-scopes.mts';
import { TYPE_WRAPPERS, unwrapOf } from '../../typed/syntax-views.mts';

const LOG_METHODS = new Set(['trace', 'debug', 'info', 'warn', 'error', 'fatal', 'log']);

export function propertyName(callee: TSESTree.MemberExpression): string | undefined {
  return !callee.computed && callee.property.type === AST_NODE_TYPES.Identifier
    ? callee.property.name
    : undefined;
}

export function lastName(node: TSESTree.Node): string | undefined {
  const value = chainEnd(unwrapOf(node, TYPE_WRAPPERS), (current) =>
    current.type === AST_NODE_TYPES.CallExpression
      ? unwrapOf(current.callee, TYPE_WRAPPERS)
      : undefined,
  );
  if (value.type === AST_NODE_TYPES.Identifier) {
    return value.name;
  }
  return value.type === AST_NODE_TYPES.MemberExpression ? propertyName(value) : undefined;
}

function isLogger(receiver: TSESTree.Node): boolean {
  const name = lastName(receiver)?.toLowerCase();
  return name !== undefined && (name === 'console' || name.includes('log'));
}

export function logLevel(call: TSESTree.CallExpression): string | undefined {
  const callee = call.callee;
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  const name = propertyName(callee);
  const console = lastName(callee.object) === 'console';
  return name !== undefined && (console || (LOG_METHODS.has(name) && isLogger(callee.object)))
    ? name
    : undefined;
}

export function caughtReferences(
  sourceCode: Readonly<TSESLint.SourceCode>,
  handler: TSESTree.CatchClause,
): TSESTree.Node[] {
  return sourceCode
    .getDeclaredVariables(handler)
    .flatMap((variable) => variable.references.map((reference) => reference.identifier));
}
