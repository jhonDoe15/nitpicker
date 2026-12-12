import type { Rule } from 'eslint';
import type { TSESTree } from '@typescript-eslint/utils';
import { withReportFilter } from '../../typed/rule-views.mts';

const callCreations = new Set(['CallExpression', 'NewExpression']);
const hookName = /^use[A-Z]/u;
const picks = new Set(['Identifier', 'MemberExpression']);
const functionTypes = new Set([
  'ArrowFunctionExpression',
  'FunctionExpression',
  'FunctionDeclaration',
]);

type Node = TSESTree.Node;

const wrappers = new Set([
  'TSAsExpression',
  'TSTypeAssertion',
  'TSNonNullExpression',
  'TSSatisfiesExpression',
  'TSInstantiationExpression',
  'ChainExpression',
]);

function unwrapped(node: Node): Node {
  let current = node;
  while (wrappers.has(current.type) && 'expression' in current) {
    current = current.expression;
  }
  return current;
}

function isPick(wrapped: Node | null | undefined): boolean {
  if (wrapped === null || wrapped === undefined) {
    return false;
  }
  const node = unwrapped(wrapped);
  if (node.type === 'ConditionalExpression') {
    return isPick(node.consequent) && isPick(node.alternate);
  }
  if (node.type === 'LogicalExpression') {
    return isPick(node.left) && isPick(node.right);
  }
  return picks.has(node.type);
}

function isFunction(
  node: Node | undefined,
): node is TSESTree.ArrowFunctionExpression | TSESTree.FunctionExpression {
  return node?.type === 'ArrowFunctionExpression' || node?.type === 'FunctionExpression';
}

function returnsOf(node: Node): TSESTree.ReturnStatement[] {
  if (node.type === 'ReturnStatement') {
    return [node];
  }
  if (functionTypes.has(node.type)) {
    return [];
  }
  return Object.entries(node)
    .filter(([key]) => key !== 'parent')
    .flatMap(([, value]: [string, unknown]) => (Array.isArray(value) ? value : [value]))
    .filter(
      (value): value is Node => typeof value === 'object' && value !== null && 'type' in value,
    )
    .flatMap(returnsOf);
}

function returnsPicks(callback: Node | undefined): boolean {
  if (!isFunction(callback)) {
    return false;
  }
  const { body } = callback;
  if (body.type !== 'BlockStatement') {
    return isPick(body);
  }
  const returns = returnsOf(body);
  return returns.length > 0 && returns.every((statement) => isPick(statement.argument));
}

function calleeName(callee: Node): string | undefined {
  if (callee.type === 'Identifier') {
    return callee.name;
  }
  return callee.type === 'MemberExpression' && callee.property.type === 'Identifier'
    ? callee.property.name
    : undefined;
}

function isStableHookCall(node: Node): boolean {
  if (node.type !== 'CallExpression') {
    return false;
  }
  const name = calleeName(node.callee) ?? '';
  if (name === 'useMemo') {
    return returnsPicks(node.arguments[0]);
  }
  return name !== 'useCallback' && hookName.test(name);
}

export function createdByCallOnly(rule: Rule.RuleModule): Rule.RuleModule {
  return withReportFilter(rule, () => {
    const pending = new Map<string, Rule.ReportDescriptor>();
    return (descriptor) => {
      if (!('messageId' in descriptor) || descriptor.messageId !== 'createdHere') {
        pending.set('use', descriptor);
        return undefined;
      }
      const use = pending.get('use');
      pending.delete('use');
      const created = 'node' in descriptor ? (descriptor.node as Node) : undefined;
      return use !== undefined &&
        created !== undefined &&
        callCreations.has(created.type) &&
        !isStableHookCall(created)
        ? use
        : undefined;
    };
  });
}
