import { type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { Context } from '../../security/security-values.mts';
import { clientRequest, failsOnlyInService, type ClientRequest } from './client-requests.mts';
import { outerRetry, type OuterRetry } from './outer-retries.mts';
import { doesOnlyRequest } from './repeated-requests.mts';
import { readsStream, sendsTheSameRequest, setsRetriesLater } from './request-changes.mts';
import { waitsForResource } from './failures/service-failures.mts';

const SETTINGS = {
  aws: { attempts: 'at least three attempts', option: 'maxAttempts', off: 'maxAttempts: 1' },
  model: { attempts: 'two retries', option: 'maxRetries', off: 'maxRetries: 0' },
} as const;

function isNested(
  context: Context,
  node: TSESTree.CallExpression,
  { request, outer }: { request: ClientRequest; outer: OuterRetry },
): boolean {
  const { failures, attempt, whole } = outer;
  if (
    failures === 'other' ||
    readsStream(context, node, attempt) ||
    !sendsTheSameRequest(context, node, outer) ||
    setsRetriesLater(context)
  ) {
    return false;
  }
  return failures === 'all'
    ? failsOnlyInService(request) && doesOnlyRequest(context, node, outer)
    : request.kind === 'model' || !waitsForResource(context, [whole]);
}

export const rule: TSESLint.RuleModule<'nested'> = {
  meta: {
    type: 'problem',
    docs: { description: 'Do not retry a client call that the client already retries' },
    schema: [],
    messages: {
      nested: [
        '`{{call}}` already retries rate limits, server errors and lost connections by default',
        '({{attempts}}), and {{outer}} repeats failures that are left after those, so a service that is',
        'failing gets several times the requests. Let one layer retry: remove the outer retry and set',
        '`{{option}}` on the client, which also honours the wait the service asks for, or build the',
        'client with `{{off}}` when the outer retry has to stay.',
      ].join(' '),
    },
  },
  create(context) {
    return {
      CallExpression(node) {
        const found = clientRequest(context, node);
        if (found === undefined) {
          return;
        }
        const outer = outerRetry(context, node);
        if (outer !== undefined && isNested(context, node, { request: found, outer })) {
          context.report({
            node,
            messageId: 'nested',
            data: {
              ...SETTINGS[found.kind],
              call: context.sourceCode.getText(node.callee),
              outer: outer.label,
            },
          });
        }
      },
    };
  },
};
