import { textOf } from '../../../../shared/values/readers.mts';
import { closing } from './java-source.mts';
import type { ForbiddenUse, TextOf } from './forbidden-types.mts';
import {
  INITIALIZER,
  TYPE,
  callSites,
  deferred,
  inExpressionLambda,
  literal,
  ownerOf,
  placeOf,
  referenced,
  type Block,
  type Place,
} from './thread-place.mts';

/**
 * Ranks `new-thread` and `thread-sleep` uses by where they sit in the blanked source. A thread
 * started once at startup and a sleep that paces a stop-flag worker loop, a short counted retry or a
 * shutdown drain get a note that does not fail the change; every other use, and every use the source
 * cannot place, keeps failing it. Only shapes that prove themselves are ranked low: anything
 * unlisted, unresolved or reachable from a request keeps failing.
 */
const LOOP = /^(?:[\w$]+\s*:\s*)?(?:for|while)\s*\(|^do$/;
/** Hooks a container calls once per application, whatever the class. */
const CONTAINER_HOOKS = new Set(['contextInitialized', 'onApplicationStart', 'onStartup']);
/** Hooks that run once per instance, so once per application only for a singleton bean. */
const BEAN_HOOKS = new Set(['afterPropertiesSet', 'start']);
const SINGLETONS = new Set([
  'Component',
  'Service',
  'Repository',
  'Controller',
  'RestController',
  'Configuration',
  'Singleton',
  'ApplicationScoped',
  'Startup',
]);
/** Class annotations known to leave a singleton's lifecycle alone; any other one may scope it. */
const NEUTRAL = new Set([
  'Lazy',
  'Primary',
  'Order',
  'DependsOn',
  'Qualifier',
  'Slf4j',
  'Log4j2',
  'RequiredArgsConstructor',
  'AllArgsConstructor',
  'NoArgsConstructor',
  'SuppressWarnings',
  'Deprecated',
]);
const DRAIN_HOOKS = new Set(['destroy', 'contextDestroyed']);
const SERVLET = new Set([
  'doGet',
  'doPost',
  'doPut',
  'doDelete',
  'doHead',
  'doOptions',
  'doPatch',
  'service',
  'doFilter',
]);
const CALLER_PAGES = /@(?:\w+Mapping|GET|POST|PUT|DELETE|PATCH|Path|Transactional)\b/;
const CALLER_CLASSES = /@(?:Transactional|RestController|Controller|Path)\b/;
/** Calls that start a thread for the lambda or class they take, whatever the receiver. */
const THREAD_CALL =
  /\bnew\s+Thread\s*\(|\bThread\s*\.\s*(?:startVirtualThread|of(?:Virtual|Platform)\s*\(\s*\)\s*\.\s*start)\s*\(|\bCompletableFuture\s*\.\s*(?:runAsync|supplyAsync)\s*\(/;
/** Calls that hand a task to their receiver, a thread only when the receiver is an executor. */
const HANDED = /\b([\w$]+)\s*\.\s*(?:submit|execute|schedule\w*)\s*\(/g;
const EXECUTOR = /^(?:\w*Executor(?:Service)?|ForkJoinPool|\w*TaskScheduler)$/;
/** A lock, connection, session or transaction the method takes before the sleep. */
const HOLDS =
  /\.\s*(?:lock|lockInterruptibly|tryLock|getConnection|openSession|beginTransaction)\s*\(/;
const RESOURCE =
  /\b(?:Connection|getConnection|Session|openSession|Transaction|beginTransaction|Statement|ResultSet|EntityManager)\b/;
const STOP_FLAG =
  /^(?:true|!?\s*(?:this\.)?[\w$]+|!\s*(?:this\.)?[\w$]+\.get\(\)|!\s*Thread\.(?:currentThread\(\)\.isInterrupted|interrupted)\(\)|!\s*[\w$]+\.isInterrupted\(\))$/;
const RETRY =
  /^for\s*\(\s*int\s+([\w$]+)\s*=\s*(\d+)\s*;\s*([\w$]+)\s*(<=?)\s*([\w$]+)\s*;\s*([\w$]+)\s*\+\+\s*\)$/;
const CALLS: Readonly<Record<string, RegExp>> = {
  'new-thread': /\b(?:start|startVirtualThread)\s*\(/,
  'thread-sleep': /\bsleep\s*\(/,
};
const CALLER_HOPS = 2;
const RETRY_LIMIT = 10;
const STARTUP_NOTE = 'Started once at startup, so this is a note, not a failure.';
const PACING_NOTE =
  'It paces a polling, worker or bounded retry loop, so this is a note, not a failure.';

function runsOnce(text: string, offset: number, { inner }: Place): boolean {
  const repeated = inner.some(({ header }) => LOOP.test(header) || deferred(header));
  return !repeated && !inExpressionLambda(text, offset);
}

/** Whether the owner is a singleton bean: a stereotype and no annotation that could scope it. */
function singleton(owner: string): boolean {
  const names = [...owner.matchAll(/@([\w$.]+)/g)].map((match) =>
    textOf(textOf(match[1]).split('.').pop()),
  );
  return (
    names.some((name) => SINGLETONS.has(name)) &&
    names.every((name) => SINGLETONS.has(name) || NEUTRAL.has(name))
  );
}

function isStartup(text: string, place: Place, hops: number): boolean {
  const { header = '', name = '', parameters = '' } = place.method ?? {};
  const owner = ownerOf(place);
  if (owner === undefined) {
    return false;
  }
  const overrides = /@Override\b/.test(header);
  const once =
    (name === INITIALIZER && header === 'static') ||
    (name === 'main' && /\bstatic\b/.test(header)) ||
    (overrides && CONTAINER_HOOKS.has(name));
  const perInstance =
    name === INITIALIZER ||
    name === textOf(TYPE.exec(owner)?.[1]) ||
    /@PostConstruct\b/.test(header) ||
    (overrides && BEAN_HOOKS.has(name) && parameters === '');
  const helper =
    hops > 0 &&
    /\bprivate\b/.test(header) &&
    !referenced(text, name) &&
    calledOnlyAtStartup(text, name, hops - 1);
  return once || (perInstance && singleton(owner)) || helper;
}

/** Whether every call of the private method `name` in the file runs once, in startup code. */
function calledOnlyAtStartup(text: string, name: string, hops: number): boolean {
  const calls = callSites(text, name);
  return (
    calls.length > 0 &&
    calls.every((index) => {
      const place = placeOf(text, index);
      return runsOnce(text, index, place) && isStartup(text, place, hops);
    })
  );
}

/** Whether `for` loop runs a counted retry of at most RETRY_LIMIT rounds whose counter only steps. */
function boundedRetry(text: string, { header, open }: Block): boolean {
  const [, counter = '', from = '', tested, compare, limit = '', stepped] =
    RETRY.exec(header) ?? [];
  const constant = new RegExp(
    String.raw`\b(?:static\s+final|final\s+static)\s+int\s+${literal(limit)}\s*=\s*(\d+)\s*;`,
  ).exec(text)?.[1];
  const to = Number(/^\d+$/.test(limit) ? limit : (constant ?? Number.NaN));
  const rounds = to - Number(from) + (compare === '<=' ? 1 : 0);
  const body = text.slice(open + 1, closing(text, open, '{}'));
  const reassigned = new RegExp(
    String.raw`(?:\b${literal(counter)}\s*(?:[-+*/%]?=(?!=)|\+\+|--))|(?:(?:\+\+|--)\s*${literal(counter)}\b)`,
  ).test(body);
  return (
    counter !== '' &&
    tested === counter &&
    stepped === counter &&
    rounds <= RETRY_LIMIT &&
    !reassigned
  );
}

/** Whether a deferred block header hands its body to another thread, judged by the receiver type. */
function handedToThread(text: string, header: string): boolean {
  return (
    THREAD_CALL.test(header) ||
    [...header.matchAll(HANDED)].some(([, receiver = '']) => {
      const declared = new RegExp(
        String.raw`([\w$.]+)\s*(?:<[^;{}()]*>)?\s+${literal(receiver)}\s*[;=,)]`,
        'g',
      );
      return [...text.matchAll(declared)].some(([, type = '']) =>
        EXECUTOR.test(textOf(type.split('.').pop())),
      );
    })
  );
}

/** Whether the loop runs on a worker thread: an overriding `run()` or a task handed to a thread. */
function onWorker(text: string, place: Place, loop: Block): boolean {
  const { inner, method, outer } = place;
  const { header = '', name = '', parameters = '' } = method ?? {};
  const named = ownerOf(place) !== undefined;
  const runnable =
    name === 'run' &&
    parameters === '' &&
    (named
      ? /@Override\b/.test(header)
      : outer.slice(-1).some((block) => handedToThread(text, block.header)));
  const before = inner.slice(0, inner.indexOf(loop));
  return (
    runnable || before.some((block) => deferred(block.header) && handedToThread(text, block.header))
  );
}

/** Whether the method answers a request, directly or as a private helper such a method calls. */
function inRequest(text: string, place: Place, hops: number): boolean {
  const { header = '', name = '' } = place.method ?? {};
  const direct =
    CALLER_PAGES.test(header) || SERVLET.has(name) || CALLER_CLASSES.test(ownerOf(place) ?? '');
  const reached =
    hops > 0 &&
    /\bprivate\b/.test(header) &&
    (referenced(text, name) ||
      callSites(text, name).some((index) => inRequest(text, placeOf(text, index), hops - 1)));
  return direct || reached;
}

function paces(text: string, offset: number, place: Place): boolean {
  const { inner, method, open, outer } = place;
  const enclosing = [...outer, ...inner];
  const loop = [...inner].reverse().find(({ header }) => LOOP.test(header) || deferred(header));
  const { header: methodHeader = '', name = '' } = method ?? {};
  const condition = (/^while\s*\((.*)\)$/.exec(loop?.header ?? '')?.[1] ?? '').trim();
  const draining =
    /@PreDestroy\b/.test(methodHeader) ||
    (/@Override\b/.test(methodHeader) && DRAIN_HOOKS.has(name));
  const blocking =
    enclosing.some(({ header }) => /^synchronized\s*\(/.test(header)) ||
    enclosing.some(({ header }) => /^try\s*\(/.test(header) && RESOURCE.test(header)) ||
    enclosing.some(({ header }) => deferred(header) && !handedToThread(text, header)) ||
    /\bsynchronized\b/.test(methodHeader) ||
    HOLDS.test(text.slice(open, offset)) ||
    inRequest(text, place, CALLER_HOPS);
  const polls =
    loop !== undefined &&
    (draining && condition !== ''
      ? true
      : (STOP_FLAG.test(condition) && onWorker(text, place, loop)) || boundedRetry(text, loop));
  return polls && !blocking && !inExpressionLambda(text, offset);
}

function offsetOf(text: string, line: number, call: RegExp): number {
  const lines = text.split('\n');
  const found = textOf(lines[line - 1]).search(call);
  return found < 0
    ? -1
    : lines.slice(0, line - 1).reduce((sum, part) => sum + part.length + 1, found);
}

/** The note that ranks a thread use low, or `undefined` when it keeps failing the change. */
export function threadNote(use: ForbiddenUse, source: TextOf): string | undefined {
  const call = CALLS[use.rule];
  const text = call !== undefined && use.file.endsWith('.java') ? source(use.file) : undefined;
  const offset = text === undefined ? -1 : offsetOf(text, use.line ?? 0, call as RegExp);
  if (text === undefined || offset < 0) {
    return undefined;
  }
  const place = placeOf(text, offset);
  const low =
    use.rule === 'new-thread'
      ? runsOnce(text, offset, place) && isStartup(text, place, CALLER_HOPS)
      : paces(text, offset, place);
  return low ? (use.rule === 'new-thread' ? STARTUP_NOTE : PACING_NOTE) : undefined;
}
