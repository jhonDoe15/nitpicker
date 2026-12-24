import {
  AST_NODE_TYPES,
  type ParserServicesWithTypeInformation,
  type TSESLint,
  type TSESTree,
} from '@typescript-eslint/utils';
import { typeServices } from '../../security/security-values.mts';
import { ignoredErrors, readsError } from './error-callbacks.mts';
import {
  isFunctionExpression,
  isListenerCall,
  nodesInside,
  promiseExecutor,
  type ExecutorSource,
  type PromiseExecutor,
} from './executor-sources.mts';
import { isStartedProcess } from './sources/child-close.mts';

type Services = ParserServicesWithTypeInformation | undefined;
type Context = Readonly<TSESLint.RuleContext<keyof typeof MESSAGES, []>>;
type Guard = {
  readonly context: Context;
  readonly services: Services;
  readonly receivers: ReadonlySet<string>;
  readonly closing: ReadonlySet<string>;
};

const ERROR_EVENT = 'error';
const ALLOWED =
  "`new Promise((resolve, reject) => { source.once('error', reject); ... })`, or a form that rejects by itself: `once` from `node:events`, `pipeline` or `finished` from `node:stream/promises`, or `util.promisify`.";

const MESSAGES = {
  missingReject: `This promise settles only from {{source}}, but its executor never rejects, so when that event source or callback fails the promise stays pending and its caller waits forever. Take \`reject\` and wire the failure to it: ${ALLOWED}`,
  ignoredError: `This callback resolves the promise without checking its error argument \`{{name}}\`, so a failed \`{{callee}}\` resolves with missing data instead of rejecting. Branch on it first: \`if ({{name}}) { reject({{name}}); return; }\`, or use \`util.promisify\`, which rejects on the error by itself.`,
  missingErrorParameter: `This callback declares no parameters, but \`{{callee}}\` passes an error first, so a failure resolves the promise with missing data instead of rejecting. Take the error and branch on it: \`(error, value) => { if (error) { reject(error); return; } resolve(value); }\`, or use \`util.promisify\`, which rejects on the error by itself.`,
  resolvesWithError: `\`{{name}}\` is passed to \`{{callee}}\` as a callback whose first argument is an error, so a failure resolves the promise with the error as its value. Pass \`(error) => (error ? reject(error) : resolve())\`, or use \`util.promisify\`, which rejects on the error by itself.`,
};

function errorReceivers(sources: readonly ExecutorSource[]): Set<string> {
  return new Set(
    sources.flatMap((source) =>
      source.kind === 'listener' && source.event === ERROR_EVENT ? [source.receiver] : [],
    ),
  );
}

function errorListeners(context: Context, found: PromiseExecutor): Set<string> {
  return new Set(
    nodesInside(context, found.executor.body)
      .filter(isListenerCall)
      .filter(
        ({ arguments: [event] }) =>
          event?.type === AST_NODE_TYPES.Literal && event.value === ERROR_EVENT,
      )
      .map(({ callee }) => context.sourceCode.getText(callee.object)),
  );
}

function isGuarded(
  { context, services, receivers, closing }: Guard,
  source: ExecutorSource,
): boolean {
  if (source.kind !== 'callback') {
    return (
      source.event === ERROR_EVENT ||
      receivers.has(source.receiver) ||
      (source.event === 'close' &&
        closing.has(source.receiver) &&
        isStartedProcess(context, source.call.callee.object))
    );
  }
  const callbacks = source.call.arguments.filter(isFunctionExpression);
  return callbacks.length > 0 && callbacks.every((fn) => readsError(context, services, fn));
}

function unguardedSource(
  context: Context,
  services: Services,
  found: PromiseExecutor,
): ExecutorSource | undefined {
  const receivers = errorReceivers(found.sources);
  const closing = errorListeners(context, found);
  return found.sources.find(
    (source) => !isGuarded({ context, services, receivers, closing }, source),
  );
}

export const rule: TSESLint.RuleModule<keyof typeof MESSAGES> = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Require a rejection path in a `new Promise` executor that waits on events, streams or callbacks',
    },
    schema: [],
    messages: MESSAGES,
  },
  create(context) {
    const services = typeServices(context);
    return {
      NewExpression(construction: TSESTree.NewExpression) {
        const found = promiseExecutor(context, construction);
        if (found === undefined) {
          return;
        }
        const { executor, resolve, rejects, sources } = found;
        if (!rejects) {
          const source = unguardedSource(context, services, found);
          if (source !== undefined) {
            context.report({
              node: executor.params
                .slice(0, 2)
                .reduce<TSESTree.Node>((_first, parameter) => parameter, executor),
              messageId: 'missingReject',
              data: { source: source.text },
            });
          }
          return;
        }
        for (const finding of ignoredErrors(context, { sources, resolve, services })) {
          context.report(finding);
        }
      },
    };
  },
};
