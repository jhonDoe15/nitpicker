import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { readLayout } from '../../typed/policy-views.mts';
import { RUNNER_OPTION_SCHEMA, vocabularyOf } from '../../runner-apis/runner-option.mts';
import {
  constantNumber,
  findVariable,
  resolveConstant,
  type SourceContext,
} from '../../analysis/constant-resolution.mts';
import { isExpectCall, memberName, moduleBindings } from '../../analysis/test-code-analysis.mts';
import { nameOf } from '../../typed/node-views.mts';
import { handedOver } from './fixed-sleep/flow.mts';
import { polls } from './fixed-sleep/waiting.mts';
import { callsTimerHelper, fakesTimers, isLibrarySleep, otherForms } from './fixed-sleep/forms.mts';
import { isPromiseExecutorSleep } from './fixed-sleep/waits.mts';

type MessageId = 'fixedSleep' | 'negativeTimeoutAssertion' | 'playwrightTimeout' | 'cypressWait';

const { DefinitionType } = TSESLint.Scope;
const TIMER_PROMISE_MODULES = new Set(['timers/promises', 'node:timers/promises']);
const FIND_QUERY = /^find(?:All)?By[A-Z]/u;
const RENDER_CALL = /^(?:render|within$)/u;
const TESTING_LIBRARY_MODULE = /^@testing-library\//u;
const VITEST_OBJECTS = new Set(['vi', 'vitest']);
const EXCEPTION_HINT = 'An exception fits only when a real wait is unavoidable.';

function isRenderResult(context: SourceContext, identifier: TSESTree.Identifier): boolean {
  const [definition] = findVariable(context, identifier, identifier.name)?.defs ?? [];
  if (definition?.type === DefinitionType.ImportBinding) {
    return (
      definition.parent.type === AST_NODE_TYPES.ImportDeclaration &&
      TESTING_LIBRARY_MODULE.test(definition.parent.source.value)
    );
  }
  return isRenderCall(
    definition?.type === DefinitionType.Variable ? definition.node.init : undefined,
  );
}

function isRenderCall(init: TSESTree.VariableDeclarator['init'] | undefined): boolean {
  const call = init?.type === AST_NODE_TYPES.AwaitExpression ? init.argument : init;
  return (
    call?.type === AST_NODE_TYPES.CallExpression &&
    call.callee.type === AST_NODE_TYPES.Identifier &&
    RENDER_CALL.test(call.callee.name)
  );
}

function isQueryReceiver(context: SourceContext, object: TSESTree.Node): boolean {
  if (object.type === AST_NODE_TYPES.Identifier) {
    return object.name === 'screen' || isRenderResult(context, object);
  }
  return (
    object.type === AST_NODE_TYPES.CallExpression &&
    object.callee.type === AST_NODE_TYPES.Identifier &&
    object.callee.name === 'within'
  );
}

function isUiWait(context: SourceContext, call: TSESTree.Node | undefined): boolean {
  if (call?.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const { callee } = call;
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return isBareUiWait(context, callee);
  }
  return callee.type === AST_NODE_TYPES.MemberExpression && isMemberUiWait(context, callee);
}

function isBareUiWait(context: SourceContext, callee: TSESTree.Identifier): boolean {
  const { name } = callee;
  return name === 'waitFor' || (FIND_QUERY.test(name) && isRenderResult(context, callee));
}

function isMemberUiWait(context: SourceContext, callee: TSESTree.MemberExpression): boolean {
  const name = memberName(callee);
  if (name === 'waitFor') {
    return VITEST_OBJECTS.has(String(nameOf(callee.object)));
  }
  return name !== undefined && FIND_QUERY.test(name) && isQueryReceiver(context, callee.object);
}

function expectsAUiWait(context: SourceContext, expectCall: TSESTree.Node): boolean {
  return (
    expectCall.type === AST_NODE_TYPES.CallExpression &&
    isExpectCall(expectCall) &&
    isUiWait(context, resolveConstant(context, expectCall.arguments[0]))
  );
}

function isCypressWait(context: SourceContext, node: TSESTree.CallExpression): boolean {
  const { callee } = node;
  const delay = constantNumber(context, node.arguments[0]);
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    callee.object.name === 'cy' &&
    memberName(callee) === 'wait' &&
    node.arguments.length > 0 &&
    delay !== undefined &&
    delay > 0
  );
}

function isPlaywrightTimeout(node: TSESTree.CallExpression): boolean {
  return (
    node.callee.type === AST_NODE_TYPES.MemberExpression &&
    memberName(node.callee) === 'waitForTimeout'
  );
}

export const rule: TSESLint.RuleModule<MessageId> = {
  meta: {
    type: 'problem',
    schema: RUNNER_OPTION_SCHEMA,
    messages: {
      fixedSleep: `Fixed sleeps are non-deterministic; wait on a condition with {{waitOnCondition}}. ${EXCEPTION_HINT}`,
      negativeTimeoutAssertion: `Do not assert absence by letting a wait time out: \`.rejects\` passes only after the full timeout, so the test is slow and depends on the delay. Advance fake timers past the delay (\`{{advanceFakeTime}}\`) and assert absence at once, such as \`expect(screen.queryByRole('tooltip')).toBeNull()\`. ${EXCEPTION_HINT}`,
      playwrightTimeout: `\`waitForTimeout\` sleeps on wall-clock time. Wait on a condition instead, such as \`await expect(locator).toBeVisible()\`. ${EXCEPTION_HINT}`,
      cypressWait: `\`cy.wait(<number>)\` sleeps on wall-clock time. Wait on a request alias (\`cy.wait('@request')\`) or retry an assertion (\`cy.get(selector).should('be.visible')\`). ${EXCEPTION_HINT}`,
    },
  },
  create(context) {
    if (readLayout().isTestFixture(context.filename)) {
      return {};
    }
    const data = vocabularyOf(context);
    const timerPromises = moduleBindings(context.sourceCode.ast, TIMER_PROMISE_MODULES);
    const sleeps = { context, timerPromises };
    const realTimers = !fakesTimers(context.sourceCode.ast);
    return {
      AwaitExpression(node) {
        const { argument } = node;
        const slept =
          isPromiseExecutorSleep(argument, timerPromises) ||
          (realTimers && isLibrarySleep(context, argument));
        if (
          slept &&
          !handedOver(context, node) &&
          !polls(node) &&
          !callsTimerHelper(sleeps, argument)
        ) {
          context.report({ node, messageId: 'fixedSleep', data });
        }
      },
      'Program:exit'(program) {
        for (const node of otherForms(sleeps, program)) {
          context.report({ node, messageId: 'fixedSleep', data });
        }
      },
      CallExpression(node) {
        if (isPlaywrightTimeout(node)) {
          context.report({ node, messageId: 'playwrightTimeout' });
        }
        if (isCypressWait(context, node)) {
          context.report({ node, messageId: 'cypressWait' });
        }
      },
      MemberExpression(node) {
        if (memberName(node) !== 'rejects') {
          return;
        }
        const expectCall = node.object;
        if (expectsAUiWait(context, expectCall)) {
          context.report({ node: expectCall, messageId: 'negativeTimeoutAssertion', data });
        }
      },
    };
  },
};
