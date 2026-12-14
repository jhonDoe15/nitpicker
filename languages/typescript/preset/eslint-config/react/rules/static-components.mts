import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Rule } from 'eslint';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { withReportFilter } from '../../typed/rule-views.mts';
import { nodesOutsideNestedFunctions } from '../../../eslint-plugin/rules/react/react-effects.mts';
import { isNode } from '../../../eslint-plugin/rules/typed/node-views.mts';
import {
  calleeNameOf,
  isCallback,
  unwrapOf,
  type Callback,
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

function returnsPicks(callback: Callback): boolean {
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

function isStableHookCall(call: TSESTree.CallExpression): boolean {
  const name = calleeNameOf(call.callee);
  if (name === 'useMemo') {
    const [factory] = call.arguments;
    return isCallback(factory) && returnsPicks(factory);
  }
  return name !== undefined && name !== 'useCallback' && HOOK_NAME.test(name);
}

function isUnstableCreation(created: unknown): boolean {
  return (
    isNode(created) &&
    CALL_CREATIONS.has(created.type) &&
    !(created.type === AST_NODE_TYPES.CallExpression && isStableHookCall(created))
  );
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
      return use !== undefined && isUnstableCreation(fieldOf(descriptor, 'node')) ? use : undefined;
    };
  });
}
