import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { lastName, namesLog } from '../silent-catch/support/names.mts';

const LOG_METHODS = new Set(['trace', 'debug', 'info', 'warn', 'error', 'fatal', 'log']);

export function propertyName(callee: TSESTree.MemberExpression): string | undefined {
  return !callee.computed && callee.property.type === AST_NODE_TYPES.Identifier
    ? callee.property.name
    : undefined;
}

function isLogger(receiver: TSESTree.Node): boolean {
  const name = lastName(receiver);
  return name !== undefined && (name === 'debug' || namesLog(name));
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
