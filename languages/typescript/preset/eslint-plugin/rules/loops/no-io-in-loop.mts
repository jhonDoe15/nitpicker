import { AST_NODE_TYPES, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { batchSuggestion } from '../../fixes/queries/batch/suggestion.mts';
import { suggestible } from '../../fixes/support/descriptors.mts';
import type { Context } from '../security/security-values.mts';
import { calleeOrigin, describePath, ioEffect, ioKind } from '../support/io-effects.mts';
import { isRelayMark } from '../writes/relays.mts';
import { isRepeatedAttempt } from './attempts/attempt-loops.mts';
import { followsHeldCursor } from './bounded/cursor-holders.mts';
import { isWorkerCall } from './bounded/worker-loops.mts';
import { outerCalls } from './builders/chain-execution.mts';
import { isEntityFactory } from './builders/entity-factories.mts';
import { onlyBuildsQuery } from './builders/built-queries.mts';
import { isUnexecutedBuilder } from './builders/unexecuted-calls.mts';
import { passesChunk } from './chunked-loops.mts';
import { passedFunction } from './clients/passed-functions.mts';
import { isPushedForConcurrency } from './shapes/concurrent-batches.mts';
import { enclosingLoop, isRetryAttempt, type EnclosingLoop } from './shapes/loop-shapes.mts';
import { leavesItsLoops } from './shapes/leaving-calls.mts';
import { isPagingCall } from './paging-calls.mts';
import { isDrainCall } from './pages/drain-loops.mts';
import { isPollingCall, isRereadInCatch } from './repeats/polling-loops.mts';
import { batchForm, GENERIC_FORM } from './advice/batch-forms.mts';
import { IO_IN_LOOP_MESSAGES } from './advice/messages.mts';
import { IO_IN_LOOP_SUGGESTIONS } from './advice/suggestion-messages.mts';
import { adviceOf, isBatchable, type Advice } from './advice/query-advice.mts';

type ReportIds = keyof typeof IO_IN_LOOP_MESSAGES;
type MessageIds = ReportIds | keyof typeof IO_IN_LOOP_SUGGESTIONS;
type Docs = { readonly requiresTypeChecking: boolean };
type Call = TSESTree.CallExpression | TSESTree.TaggedTemplateExpression;
type Effect = NonNullable<ReturnType<typeof ioEffect>>;

const QUERY = 'query';

function messageIdOf(effect: Effect, concurrent: boolean, advice: Advice): ReportIds {
  if (advice === 'dependentQuery') {
    return advice;
  }
  if (effect.kind === 'remote') {
    return 'request';
  }
  if (effect.cache) {
    return 'cacheQuery';
  }
  if (advice !== QUERY) {
    return advice;
  }
  return concurrent ? 'concurrentQuery' : QUERY;
}

function isLoopCall(node: Call, found: EnclosingLoop, context: Context): boolean {
  const { visitorKeys } = context.sourceCode;
  return !(
    isRetryAttempt(node, found.loop, visitorKeys) ||
    isRepeatedAttempt(node, found.loop, context) ||
    isPagingCall(node, found.loop, visitorKeys) ||
    followsHeldCursor(node, found.loop, visitorKeys) ||
    isDrainCall(node, found.loop, context) ||
    isPollingCall(node, found.loop, context) ||
    isWorkerCall(node, found.loop, context) ||
    isRereadInCatch(node, found.loop, context)
  );
}

type Repeated = { readonly found: EnclosingLoop; readonly effect: Effect };

function isExempt(node: Call, { found, effect }: Repeated, context: Context): boolean {
  return (
    effect.kind === 'message' ||
    passesChunk(node, found, context) ||
    isRelayMark(node, context) ||
    leavesItsLoops(node, context) ||
    isEntityFactory(node, context) ||
    isUnexecutedBuilder(node, context) ||
    onlyBuildsQuery(node, context)
  );
}

function repeatedEffect(node: Call, context: Context): Repeated | undefined {
  const found = enclosingLoop(node, context);
  if (found === undefined || !isLoopCall(node, found, context)) {
    return undefined;
  }
  const effect = ioEffect(node, context);
  return effect === undefined || isExempt(node, { found, effect }, context)
    ? undefined
    : { found, effect };
}

type Finding = {
  readonly node: Call;
  readonly descriptor: TSESLint.ReportDescriptor<MessageIds>;
};

function report(context: Context, { node, descriptor }: Finding, advice: Advice): void {
  const batchable = node.type === AST_NODE_TYPES.CallExpression && isBatchable(advice);
  const suggestion = batchable ? batchSuggestion(context, node) : undefined;
  context.report(suggestion === undefined ? descriptor : suggestible(descriptor, suggestion));
}

function reportRepeated(context: Context, node: Call, { found, effect }: Repeated): void {
  const concurrent = found.concurrent === true || isPushedForConcurrency(node, context.sourceCode);
  const reportedByOuter = outerCalls(node).some((outer) => ioKind(outer, context) === effect.kind);
  if ((concurrent && effect.kind === 'remote') || reportedByOuter) {
    return;
  }
  const advice = adviceOf(node, found, context);
  const descriptor = {
    node,
    messageId: messageIdOf(effect, concurrent, advice),
    data: {
      callee: describePath(effect.path),
      form: batchForm(String(effect.path[0]), calleeOrigin(node, context)?.pkg),
    },
  };
  report(context, { node, descriptor }, advice);
}

function reportPassed(context: Context, call: TSESTree.CallExpression): void {
  const passed = passedFunction(call, context);
  if (
    passed === undefined ||
    passed.effect.kind === 'message' ||
    (passed.concurrent && passed.effect.kind === 'remote')
  ) {
    return;
  }
  const { node, effect, concurrent } = passed;
  context.report({
    node,
    messageId: messageIdOf(effect, concurrent, QUERY),
    data: { callee: describePath(effect.path), form: GENERIC_FORM },
  });
}

export const rule: TSESLint.RuleModule<MessageIds, [], Docs> = {
  meta: {
    type: 'problem',
    docs: {
      description: 'Do not run a database query or a remote request once per loop item',
      requiresTypeChecking: true,
    },
    hasSuggestions: true,
    schema: [],
    messages: { ...IO_IN_LOOP_MESSAGES, ...IO_IN_LOOP_SUGGESTIONS },
  },
  create(context) {
    function check(node: Call): void {
      const repeated = repeatedEffect(node, context);
      if (repeated !== undefined) {
        reportRepeated(context, node, repeated);
      }
    }
    function checkCall(node: TSESTree.CallExpression): void {
      check(node);
      reportPassed(context, node);
    }
    return { CallExpression: checkCall, TaggedTemplateExpression: check };
  },
};
