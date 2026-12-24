import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import path from 'node:path';
import {
  constantNumber,
  registrationRoot,
  resolveConstant,
  isTestFactoryMember,
  isTestFunctionName,
} from '../../analysis/test-code-analysis.mts';
import { isIntegrationTestFor as untypedIsIntegrationTestFor } from '../../../../layout/end-to-end-tests.mts';
import { isNamedMember } from '../../typed/syntax-views.mts';
import { suggestible } from '../../../fixes/support/descriptors.mts';
import { raisedTimeoutFix } from '../../../fixes/tests/raised-timeout-fix.mts';
import {
  isFunctionNode,
  findVariable,
  resolveFunction,
  type SourceContext,
} from '../../analysis/constant-resolution.mts';
import {
  timeoutLimits,
  timeoutPolicy,
  type TimeoutLimits,
} from '../processes/timeouts/timeout-policy.mts';

type MessageId = 'raisedTimeout' | 'unknownTimeout' | 'dropTimeout';
type Context = Readonly<TSESLint.RuleContext<MessageId, []>>;
type TimeoutNode = { readonly node: TSESTree.Node; readonly hook: boolean };
type TimeoutProperty = TSESTree.Property & { readonly key: TSESTree.Identifier };

export const isIntegrationTestFor: (
  file: string,
  policy: Readonly<Record<string, unknown>>,
) => boolean = untypedIsIntegrationTestFor;

export { TEST_TIMEOUT_CEILING_MS } from '../../../../../../../shared/test-timeouts/resolve.mts';

const HOOK_TIMEOUT = 'hookTimeout';
const TEARDOWN_TIMEOUT = 'teardownTimeout';
export const TEST_HOOKS: ReadonlySet<string> = new Set([
  'beforeAll',
  'beforeEach',
  'afterAll',
  'afterEach',
  'before',
  'after',
]);
const HOOK_TIMEOUT_KEYS = [HOOK_TIMEOUT, TEARDOWN_TIMEOUT];
const TIMEOUT_KEYS = new Set(['timeout', 'testTimeout', HOOK_TIMEOUT, TEARDOWN_TIMEOUT]);

function timeoutProperties(
  context: SourceContext,
  node: TSESTree.Node | undefined,
): TimeoutProperty[] {
  const resolved = resolveConstant(context, node);
  if (resolved?.type !== AST_NODE_TYPES.ObjectExpression) {
    return [];
  }
  return resolved.properties.filter(
    (property): property is TimeoutProperty =>
      property.type === AST_NODE_TYPES.Property &&
      !property.computed &&
      property.key.type === AST_NODE_TYPES.Identifier &&
      TIMEOUT_KEYS.has(property.key.name),
  );
}

function firstArgumentTimeouts(node: TSESTree.CallExpression): TimeoutNode[] {
  return node.arguments.slice(0, 1).map((argument) => ({ node: argument, hook: false }));
}

function globalTimeouts(
  context: SourceContext,
  node: TSESTree.CallExpression,
): TimeoutNode[] | undefined {
  if (isNamedMember(node.callee, 'vi', 'setConfig')) {
    return timeoutProperties(context, node.arguments[0]).map((property) => ({
      node: property.value,
      hook: HOOK_TIMEOUT_KEYS.includes(property.key.name),
    }));
  }
  return isNamedMember(node.callee, 'jest', 'setTimeout') ? firstArgumentTimeouts(node) : undefined;
}

function isChainedTimeout({ callee }: TSESTree.CallExpression): boolean {
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.computed ||
    callee.property.name !== 'timeout'
  ) {
    return false;
  }
  return (
    callee.object.type === AST_NODE_TYPES.ThisExpression ||
    isTestFunctionName(registrationRoot(callee.object))
  );
}

function argumentTimeouts(
  context: SourceContext,
  argument: TSESTree.CallExpressionArgument | undefined,
  hook = false,
): TimeoutNode[] {
  if (argument === undefined || isFunctionNode(argument)) {
    return [];
  }
  const properties = timeoutProperties(context, argument);
  if (properties.length > 0) {
    return properties.map((property) => ({
      node: property.value,
      hook: hook || HOOK_TIMEOUT_KEYS.includes(property.key.name),
    }));
  }
  return resolveConstant(context, argument).type === AST_NODE_TYPES.ObjectExpression
    ? []
    : [{ node: argument, hook }];
}

function isFactoryCall(callee: TSESTree.Node): boolean {
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    isTestFactoryMember(callee.property.name)
  );
}

function isHookCall(
  root: string | undefined,
  callee: TSESTree.Node,
): callee is TSESTree.Identifier {
  return root !== undefined && TEST_HOOKS.has(root) && callee.type === AST_NODE_TYPES.Identifier;
}

const RUNNERS = new Set(
  '@jest/globals @playwright/test bun:test mocha node:test vitest'.split(' '),
);

function isOtherFunction(context: SourceContext, callee: TSESTree.Identifier): boolean {
  const definition = findVariable(context, callee, callee.name)?.defs[0];
  const declaration = definition?.parent;
  return (
    definition !== undefined &&
    !(
      declaration?.type === AST_NODE_TYPES.ImportDeclaration &&
      RUNNERS.has(declaration.source.value)
    )
  );
}

function registersCallback(context: SourceContext, node: TSESTree.CallExpression): boolean {
  const [first] = node.arguments;
  return (
    first !== undefined && (isFunctionNode(first) || resolveFunction(context, first) !== undefined)
  );
}

function registersHook(
  context: SourceContext,
  node: TSESTree.CallExpression,
  root: string | undefined,
): boolean {
  return (
    isHookCall(root, node.callee) &&
    (!isOtherFunction(context, node.callee) || registersCallback(context, node))
  );
}

function timeoutNodes(context: SourceContext, node: TSESTree.CallExpression): TimeoutNode[] {
  const global = globalTimeouts(context, node);
  if (global !== undefined) {
    return global;
  }
  if (isChainedTimeout(node)) {
    return firstArgumentTimeouts(node);
  }
  const root = registrationRoot(node.callee);
  if (isFactoryCall(node.callee)) {
    return [];
  }
  if (registersHook(context, node, root)) {
    return node.arguments
      .slice(1, 2)
      .flatMap((argument) => argumentTimeouts(context, argument, true));
  }
  if (!(isTestFunctionName(root) && node.arguments.some(isFunctionNode))) {
    return [];
  }
  return node.arguments.slice(1).flatMap((argument) => argumentTimeouts(context, argument));
}

function reportTimeout(
  context: Context,
  { node: timeout, hook }: TimeoutNode,
  limits: TimeoutLimits,
): void {
  const ceiling = hook ? limits.hookDeclarationCeilingMs : limits.testDeclarationCeilingMs;
  const data = { ceiling: String(ceiling), kind: hook ? 'hook' : 'test' };
  const value = constantNumber(context, timeout);
  if (value === undefined) {
    context.report({ node: timeout, messageId: 'unknownTimeout', data });
    return;
  }
  if (value <= 0 || value > ceiling) {
    const plan = raisedTimeoutFix(context.sourceCode, timeout);
    context.report(
      suggestible(
        { node: timeout, messageId: 'raisedTimeout', data },
        { messageId: 'dropTimeout', plan },
      ),
    );
  }
}

export const rule: TSESLint.RuleModule<MessageId> = {
  meta: {
    type: 'problem',
    hasSuggestions: true,
    schema: [],
    messages: {
      raisedTimeout:
        'Keep the {{kind}} timeout between 1 and {{ceiling}} ms for this test project. Make the test faster or configure its named project timeout in tools.tests.timeouts.',
      unknownTimeout:
        'Give the {{kind}} timeout as a number between 1 and {{ceiling}} ms written in this file, or keep the default.',
      dropTimeout: 'Remove the timeout and keep the default.',
    },
  },
  create(context) {
    const policy = timeoutPolicy(context.settings);
    const file = path.relative(context.cwd, context.filename).replaceAll('\\', '/');
    const limits = timeoutLimits(policy, file, isIntegrationTestFor(file, policy));
    return {
      CallExpression(node) {
        for (const timeout of timeoutNodes(context, node)) {
          reportTimeout(context, timeout, limits);
        }
      },
    };
  },
};
