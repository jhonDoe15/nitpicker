import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { resolveConstant, resolveFunction } from '../../analysis/constant-resolution.mts';
import {
  exitsLoop,
  isLoop,
  isTestedLoop,
  retryingTry,
  type TestedLoop,
} from '../../loops/shapes/loop-shapes.mts';
import { importedBindings } from '../../security/imported-names.mts';
import { memberName, staticKey, unwrapped, type Context } from '../../security/security-values.mts';
import { ancestorsOf, contains } from '../../analysis/ancestry/ancestry.mts';
import { isCallback, isFunction, type Callback } from '../../typed/syntax-views.mts';
import { functionAnswer, pathsOf, type Reading } from './failures/failure-paths.mts';
import { runsPlainCalls } from './failures/plain-steps.mts';
import { decidesOutside } from './failures/loop-decisions.mts';
import { everyNode, isDefinedIn } from './failures/read-names.mts';
import {
  OTHER_FAILURE,
  OVERLOADS,
  namedVerdict,
  type Failure,
} from './failures/service-failures.mts';

type Failures = 'all' | 'overload' | 'other';
export type OuterRetry = {
  readonly label: string;
  readonly failures: Failures;
  readonly attempt: TSESTree.Node;
  readonly whole: TSESTree.Node;
  readonly params: readonly TSESTree.Node[];
};
type Repeats = (failure: Failure) => boolean;
type Library = {
  readonly name: string;
  readonly count: string;
  readonly single: number;
  readonly filters: ReadonlySet<string>;
};

const PICKS = new Set(['shouldRetry', 'shouldConsumeRetry']);
const LIBRARIES = new Map<string, Library>([
  ['p-retry', { name: 'default', count: 'retries', single: 0, filters: PICKS }],
  ['async-retry', { name: 'default', count: 'retries', single: 0, filters: new Set() }],
  [
    'exponential-backoff',
    { name: 'backOff', count: 'numOfAttempts', single: 1, filters: new Set(['retry']) },
  ],
]);
const ABORT = 'AbortError';
const MAX_CALLS = 40;

function libraryOf(context: Context, callee: TSESTree.Node): Library | undefined {
  const binding =
    callee.type === AST_NODE_TYPES.Identifier
      ? importedBindings(context.sourceCode.ast).get(callee.name)
      : undefined;
  const library = LIBRARIES.get(String(binding?.module));
  return library?.name === binding?.name ? library : undefined;
}

function reading(
  context: Context,
  failure: Failure,
  { source, bail }: { source?: TSESTree.Node | undefined; bail?: string | undefined },
): Reading {
  return {
    context,
    failure,
    sources: source ? [source] : [],
    bail,
    steps: 0,
    budget: { left: MAX_CALLS },
  };
}

function filterRepeats(context: Context, filter: TSESTree.Node): Repeats {
  const chosen = isCallback(filter) ? filter : resolveFunction(context, filter);
  if (chosen === undefined || !isFunction(chosen)) {
    return (failure) => namedVerdict(filter, failure) === 'yes';
  }
  return (failure) =>
    ['yes', 'either'].includes(
      functionAnswer(reading(context, failure, { source: chosen.params[0] }), chosen),
    );
}

function listenerRepeats(context: Context, listener: TSESTree.Node): Repeats | undefined {
  const heard = isCallback(listener) ? listener : resolveFunction(context, listener);
  if (heard === undefined || !isFunction(heard)) {
    return undefined;
  }
  const { body } = heard;
  if (body.type !== AST_NODE_TYPES.BlockStatement) {
    return () => runsPlainCalls(context, body);
  }
  return (failure) => {
    const paths = pathsOf(reading(context, failure, { source: heard.params[0] }), body.body);
    return paths.goesOn || paths.exits.some(({ type }) => type === AST_NODE_TYPES.ReturnStatement);
  };
}

function optionRepeats(
  context: Context,
  library: Library,
  property: TSESTree.Node,
): Repeats | undefined {
  const key = staticKey(property);
  if (key === undefined || property.type !== AST_NODE_TYPES.Property) {
    return undefined;
  }
  const { value } = property;
  if (library.filters.has(key)) {
    return filterRepeats(context, value);
  }
  if (key === library.count) {
    const count = resolveConstant(context, value);
    const once = count.type === AST_NODE_TYPES.Literal && count.value === library.single;
    return once ? undefined : () => true;
  }
  return key === 'onFailedAttempt' ? listenerRepeats(context, value) : () => true;
}

function optionsRepeat(
  context: Context,
  library: Library,
  node: TSESTree.Node | undefined,
): Repeats | undefined {
  const options = resolveConstant(context, node);
  if (options === undefined) {
    return () => true;
  }
  if (options.type !== AST_NODE_TYPES.ObjectExpression) {
    return undefined;
  }
  const all = options.properties.map((property) => optionRepeats(context, library, property));
  return all.includes(undefined)
    ? undefined
    : (failure) => all.every((repeats) => repeats?.(failure) === true);
}

function chosenFailures(repeats: Repeats): Failures {
  if (!OVERLOADS.some(repeats)) {
    return 'other';
  }
  return repeats(OTHER_FAILURE) ? 'all' : 'overload';
}

function handlersAround(call: TSESTree.Node, whole: TSESTree.Node): TSESTree.CatchClause[] {
  return ancestorsOf(call)
    .filter((node) => contains(whole, node))
    .flatMap((node) =>
      node.type === AST_NODE_TYPES.TryStatement && contains(node.block, call) && node.handler
        ? [node.handler]
        : [],
    );
}

function isAbort(node: TSESTree.Node): boolean {
  if (node.type !== AST_NODE_TYPES.NewExpression) {
    return false;
  }
  const callee = unwrapped(node.callee);
  return callee.type === AST_NODE_TYPES.MemberExpression
    ? memberName(callee) === ABORT
    : callee.type === AST_NODE_TYPES.Identifier && callee.name === ABORT;
}

function isSameFailure(
  context: Context,
  handler: TSESTree.CatchClause,
  thrown: TSESTree.Node,
): boolean {
  const node = unwrapped(thrown);
  if (node.type === AST_NODE_TYPES.NewExpression) {
    return !isAbort(node) && context.sourceCode.getText(node.callee).endsWith('Error');
  }
  return handler.param !== null && isDefinedIn(context, node, handler.param);
}

function passesOn(
  context: Context,
  handler: TSESTree.CatchClause,
  { failure, bail }: { failure: Failure; bail?: string | undefined },
): boolean {
  const { exits } = pathsOf(
    reading(context, failure, { source: handler.param ?? undefined, bail }),
    handler.body.body,
  );
  return exits.some(
    (exit) =>
      exit.type === AST_NODE_TYPES.ThrowStatement && isSameFailure(context, handler, exit.argument),
  );
}

function aborts(context: Context, retried: Callback, bail: string | undefined): boolean {
  return everyNode(context, retried.body).some(
    (node) =>
      isAbort(node) ||
      (node.type === AST_NODE_TYPES.CallExpression &&
        node.callee.type === AST_NODE_TYPES.Identifier &&
        node.callee.name === bail),
  );
}

function bailName({ params: [first] }: Callback): string | undefined {
  return first?.type === AST_NODE_TYPES.Identifier ? first.name : undefined;
}

function wrapperRetry(
  context: Context,
  request: TSESTree.CallExpression,
  retried: Callback,
): OuterRetry | undefined {
  const wrapper = retried.parent;
  if (wrapper.type !== AST_NODE_TYPES.CallExpression || wrapper.arguments[0] !== retried) {
    return undefined;
  }
  const library = libraryOf(context, wrapper.callee);
  const options = library && optionsRepeat(context, library, wrapper.arguments[1]);
  const bail = bailName(retried);
  const handlers = handlersAround(request, retried);
  if (options === undefined || (handlers.length === 0 && aborts(context, retried, bail))) {
    return undefined;
  }
  return {
    label: `\`${context.sourceCode.getText(wrapper.callee)}\``,
    failures: chosenFailures(
      (failure) =>
        handlers.every((handler) => passesOn(context, handler, { failure, bail })) &&
        options(failure),
    ),
    attempt: retried.body,
    whole: wrapper,
    params: retried.params,
  };
}

function goesRound(context: Context, handler: TSESTree.CatchClause, failure: Failure): boolean {
  const paths = pathsOf(
    reading(context, failure, { source: handler.param ?? undefined }),
    handler.body.body,
  );
  return paths.goesOn || paths.exits.some(({ type }) => type === AST_NODE_TYPES.ContinueStatement);
}

function loopRetry(
  context: Context,
  request: TSESTree.CallExpression,
  loop: TestedLoop,
): OuterRetry | undefined {
  const attempt = retryingTry(loop, request);
  const handler = attempt?.handler ?? undefined;
  if (
    attempt === undefined ||
    handler === undefined ||
    !exitsLoop(attempt.block, context.sourceCode.visitorKeys) ||
    decidesOutside(context, handler, loop)
  ) {
    return undefined;
  }
  const inner = handlersAround(request, attempt.block);
  return {
    label: 'this retry loop',
    failures: chosenFailures(
      (failure) =>
        inner.every((each) => passesOn(context, each, { failure })) &&
        goesRound(context, handler, failure),
    ),
    attempt: attempt.block,
    whole: loop,
    params: [],
  };
}

export function outerRetry(
  context: Context,
  request: TSESTree.CallExpression,
): OuterRetry | undefined {
  const around = ancestorsOf(request).find((node) => isFunction(node) || isLoop(node));
  if (around === undefined) {
    return undefined;
  }
  if (isLoop(around)) {
    return isTestedLoop(around) ? loopRetry(context, request, around) : undefined;
  }
  return isCallback(around) ? wrapperRetry(context, request, around) : undefined;
}
