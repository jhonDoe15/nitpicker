import {
  UNBOUNDED_FAN_OUT,
  UNBOUNDED_REACTIVE_FAN_OUT,
} from '../../../../catalog/kotlin/rules/source-rule-names.mts';

export const TASK_ALLOWED = [
  'Hold one `Semaphore(8)` created outside the loop and run each call in `permits.withPermit { ... }`,',
  'await fixed-size chunks (`items.chunked(20)`), or make one batch call when the API has one.',
  'An exception fits only when the collection is always small.',
].join(' ');

export const CONSEQUENCE = 'so a large collection exhausts the';

export const OPERATOR_ALLOWED = {
  operator: [
    'Pass a concurrency limit (`flatMap({ fetch(it) }, 8)`), use `concatMap` for one call at a time,',
    'or `buffer(20)` and make one batch call per chunk.',
  ].join(' '),
  combinator: [
    'Build the list through `Flux.fromIterable(items).flatMap({ fetch(it) }, 8).collectList()`,',
    'or make one batch call when the API has one.',
  ].join(' '),
  flow: 'Keep the default concurrency (16) or pass a small limit (`flatMapMerge(8) { ... }`).',
};

export const EXCEPTION = 'An exception fits only when the collection is always small.';

export const FAN_OUT_MESSAGES = {
  [UNBOUNDED_FAN_OUT]: [
    'A task started for every element of a collection makes a remote or message call,',
    `${CONSEQUENCE} connections or rate limit of the remote service. ${TASK_ALLOWED}`,
  ].join(' '),
  [UNBOUNDED_REACTIVE_FAN_OUT]: [
    'A Reactor or Flow operator subscribes to a remote or message call for every element of a collection',
    '(`Mono.zip`, `Mono.when`, `flatMapMerge(Int.MAX_VALUE)`), or up to 256 at once (`flatMap` and `Flux.merge`',
    'without a concurrency argument), so a large collection exhausts the connections or rate limit of the',
    `remote service. ${OPERATOR_ALLOWED.operator} ${EXCEPTION}`,
  ].join(' '),
};

export const kotlinSourceRules = { messages: FAN_OUT_MESSAGES };
