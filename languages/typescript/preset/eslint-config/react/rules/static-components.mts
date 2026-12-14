import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Rule } from 'eslint';
import { withReportFilter } from '../../typed/rule-views.mts';
import { nodesOutsideNestedFunctions } from '../../../eslint-plugin/rules/react/react-effects.mts';
import { isNode } from '../../../eslint-plugin/rules/typed/node-views.mts';
import {
  calleeNameOf,
  isCallback,
  unwrapOf,
} from '../../../eslint-plugin/rules/typed/syntax-views.mts';

type Node = TSESTree.Node;

const CALL_CREATIONS = new Set<string>([
  AST_NODE_TYPES.CallExpression,
  AST_NODE_TYPES.NewExpression,
]);
const HOOK_NAME = /^use[A-Z]/u;
const PICKS = new Set<string>([AST_NODE_TYPES.Identifier, AST_NODE_TYPES.MemberExpression]);
const WRAPPERS = [
  AST_NODE_TYPES.TSAsExpression,
  AST_NODE_TYPES.TSTypeAssertion,
  AST_NODE_TYPES.TSNonNullExpression,
  AST_NODE_TYPES.TSSatisfiesExpression,
  AST_NODE_TYPES.TSInstantiationExpression,
  AST_NODE_TYPES.ChainExpression,
];

/** Whether every value the expression can produce is a name or a member read, through `?:`, `&&`, `||` and `??`. */
function isPick(expression: Node): boolean {
  const pending = [expression];
  for (const wrapped of pending) {
    const node = unwrapOf(wrapped, WRAPPERS);
    if (node.type === AST_NODE_TYPES.ConditionalExpression) {
      pending.push(node.consequent, node.alternate);
    } else if (node.type === AST_NODE_TYPES.LogicalExpression) {
      pending.push(node.left, node.right);
    } else if (!PICKS.has(node.type)) {
      return false;
    }
  }
  return true;
}

function returnsPicks(callback: Node | undefined): boolean {
  if (!isCallback(callback)) {
    return false;
  }
  const { body } = callback;
  if (body.type !== AST_NODE_TYPES.BlockStatement) {
    return isPick(body);
  }
  const returns = nodesOutsideNestedFunctions(body).filter(
    (node): node is TSESTree.ReturnStatement => node.type === AST_NODE_TYPES.ReturnStatement,
  );
  return (
    returns.length > 0 && returns.every(({ argument }) => argument !== null && isPick(argument))
  );
}

function isStableHookCall(node: Node): boolean {
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const name = calleeNameOf(node.callee) ?? '';
  if (name === 'useMemo') {
    return returnsPicks(node.arguments[0]);
  }
  return name !== 'useCallback' && HOOK_NAME.test(name);
}

function createdNode(descriptor: Rule.ReportDescriptor): Node | undefined {
  const node: unknown = 'node' in descriptor ? descriptor.node : undefined;
  return isNode(node) ? node : undefined;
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
      const created = createdNode(descriptor);
      return use !== undefined &&
        created !== undefined &&
        CALL_CREATIONS.has(created.type) &&
        !isStableHookCall(created)
        ? use
        : undefined;
    };
  });
}
