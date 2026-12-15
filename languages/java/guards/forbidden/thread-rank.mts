import { textOf } from '../../../../shared/values/readers.mts';
import { closing } from './java-source.mts';
import type { ForbiddenUse, TextOf } from './forbidden-types.mts';

/**
 * Ranks `new-thread` and `thread-sleep` uses by where they sit in the blanked source. A thread
 * started once at startup and a sleep that paces a stop-flag worker loop, a short counted retry or a
 * shutdown drain get a note that does not fail the change; every other use, and every use the source
 * cannot place, keeps failing it. The enclosing blocks come from brace matching on the blanked text:
 * no parser needed. Only shapes that prove themselves are ranked low, so anything unlisted fails.
 */
type Block = { readonly header: string; readonly open: number };
type Method = { readonly header: string; readonly name: string; readonly parameters: string };
type Place = {
  readonly inner: readonly Block[];
  readonly method?: Method;
  readonly open: number;
  readonly outer: readonly Block[];
};

const LOOP = /^(?:[\w$]+\s*:\s*)?(?:for|while)\s*\(|^do$/;
const METHOD = /([\w$]+)\s*\(([^()]*)\)\s*(?:throws\s+[\w.$,\s]+)?$/;
const TYPE = /\b(?:class|enum|record)\s+([\w$]+)/;
const NOT_METHODS = new Set(['if', 'for', 'while', 'switch', 'catch', 'synchronized', 'try']);
/** Hooks a container calls once per application, whatever the class. */
const CONTAINER_HOOKS = new Set(['contextInitialized', 'onApplicationStart', 'onStartup']);
/** Hooks that run once per instance, so once per application only for a singleton bean. */
const BEAN_HOOKS = new Set(['afterPropertiesSet', 'start']);
const SINGLETON =
  /@(?:Component|Service|Repository|Controller|RestController|Configuration|Singleton|ApplicationScoped|Startup)\b/;
const DRAIN_HOOKS = new Set(['destroy', 'contextDestroyed']);
const CALLER_PAGES = /@(?:\w+Mapping|GET|POST|PUT|DELETE|PATCH|Path|Transactional)\b/;
const CALLER_CLASSES = /@(?:Transactional|RestController|Controller|Path)\b/;
/** Calls that hand a lambda or anonymous class to another thread. */
const SUBMITTED =
  /(?:\.\s*(?:submit|execute|runAsync|supplyAsync|schedule\w*|start)|new\s+Thread|startVirtualThread)\s*\(/;
const LOCKED = /\.\s*(?:lock|lockInterruptibly|tryLock)\s*\(/;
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

/** `name` as a literal regular expression part: Java names may hold `$`. */
function literal(name: string): string {
  return name.replaceAll('$', String.raw`\$`);
}

/** Whether a block header opens a lambda or an anonymous class, whose body runs later. */
function deferred(header: string): boolean {
  if (header.endsWith('->')) {
    return true;
  }
  let depth = 0;
  for (let at = header.length - 1; at >= 0 && header.endsWith(')'); at -= 1) {
    depth += { ')': 1, '(': -1 }[header.charAt(at)] ?? 0;
    if (depth === 0) {
      return /\bnew\s+[\w.$<>?,\s]+$/.test(header.slice(0, at));
    }
  }
  return false;
}

/** The blocks open at `offset`, each with the text from the statement boundary to its brace. */
function blocksAt(text: string, offset: number): Block[] {
  const blocks: Block[] = [];
  let boundary = 0;
  let depth = 0;
  for (let at = 0; at < offset; at += 1) {
    const character = text.charAt(at);
    depth += { '(': 1, ')': -1 }[character] ?? 0;
    if (character === '{') {
      blocks.push({ header: text.slice(boundary, at).trim(), open: at });
    } else if (character === '}') {
      blocks.pop();
    }
    boundary = '{}'.includes(character) || (character === ';' && depth === 0) ? at + 1 : boundary;
  }
  return blocks;
}

/** Whether `offset` sits in the body of an expression lambda of its own statement. */
function inExpressionLambda(text: string, offset: number): boolean {
  const before = text.slice(0, offset);
  let depth = 0;
  let inside = false;
  for (
    let at =
      Math.max(before.lastIndexOf(';'), before.lastIndexOf('{'), before.lastIndexOf('}')) + 1;
    at < offset;
    at += 1
  ) {
    inside ||= text.startsWith('->', at);
    depth = text.startsWith('->', at) ? 0 : depth + ({ '(': 1, ')': -1 }[text.charAt(at)] ?? 0);
    inside &&= depth >= 0;
  }
  return inside;
}

function methodOf(header: string): Method | undefined {
  const match = METHOD.exec(header);
  const name = textOf(match?.[1]);
  const declared = match !== null && !NOT_METHODS.has(name) && !deferred(header);
  return declared ? { header, name, parameters: textOf(match[2]).trim() } : undefined;
}

/** The blocks around `offset`, split at the nearest method or initializer: inside and around it. */
function placeOf(text: string, offset: number): Place {
  const blocks = blocksAt(text, offset);
  const headers = ['', ...blocks.map(({ header }) => header)];
  const at = blocks.findLastIndex(
    ({ header }, index) =>
      methodOf(header) !== undefined ||
      (/^(?:static)?$/.test(header) && TYPE.test(textOf(headers[index]))),
  );
  const header = blocks[at]?.header ?? '';
  return {
    inner: blocks.slice(at + 1),
    open: blocks[at]?.open ?? -1,
    outer: blocks.slice(0, Math.max(at, 0)),
    ...(at < 0 ? {} : { method: methodOf(header) ?? { header, name: '<init>', parameters: '' } }),
  };
}

/** The header of the type that declares the method directly, or `undefined` for a nested body. */
function ownerOf({ outer }: Place): string | undefined {
  const last = outer.at(-1)?.header ?? '';
  return TYPE.test(last) ? last : undefined;
}

function runsOnce(text: string, offset: number, { inner }: Place): boolean {
  const repeated = inner.some(({ header }) => LOOP.test(header) || deferred(header));
  return !repeated && !inExpressionLambda(text, offset);
}

function isStartup(text: string, place: Place, hops: number): boolean {
  const { header = '', name = '', parameters = '' } = place.method ?? {};
  const owner = ownerOf(place);
  if (owner === undefined) {
    return false;
  }
  const overrides = /@Override\b/.test(header);
  const once =
    (name === '<init>' && header === 'static') ||
    (name === 'main' && /\bstatic\b/.test(header)) ||
    (overrides && CONTAINER_HOOKS.has(name));
  const perInstance =
    name === '<init>' ||
    name === textOf(TYPE.exec(owner)?.[1]) ||
    /@PostConstruct\b/.test(header) ||
    (overrides && BEAN_HOOKS.has(name) && parameters === '');
  const singleton = SINGLETON.test(owner) && !/@Scope\b/.test(owner);
  const helper =
    hops > 0 &&
    /\bprivate\b/.test(header) &&
    !new RegExp(String.raw`::\s*${literal(name)}\b`).test(text) &&
    calledOnlyAtStartup(text, name, hops - 1);
  return once || (perInstance && singleton) || helper;
}

/** Whether every call of the private method `name` in the file runs once, in startup code. */
function calledOnlyAtStartup(text: string, name: string, hops: number): boolean {
  const calls = [...text.matchAll(new RegExp(String.raw`(?<![\w$.])${literal(name)}\s*\(`, 'g'))]
    .map((call) => call.index)
    .filter(
      (index) =>
        !/^(?:throws\b|\{)/.test(
          text.slice(closing(text, text.indexOf('(', index)) + 1).trimStart(),
        ),
    );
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

/** Whether the code at the loop runs on a worker thread: a `run()` or a task handed to a thread. */
function onWorker({ inner, method, outer }: Place, loop: Block): boolean {
  const { header = '', name = '', parameters = '' } = method ?? {};
  const runnable =
    name === 'run' &&
    parameters === '' &&
    (/@Override\b/.test(header) || outer.slice(-1).some((block) => deferred(block.header)));
  const before = inner.slice(0, inner.indexOf(loop));
  return runnable || before.some((block) => deferred(block.header) && SUBMITTED.test(block.header));
}

function paces(text: string, offset: number, place: Place): boolean {
  const { inner, method, open, outer } = place;
  const loop = [...inner].reverse().find(({ header }) => LOOP.test(header) || deferred(header));
  const { header: methodHeader = '', name = '' } = method ?? {};
  const condition = (/^while\s*\((.*)\)$/.exec(loop?.header ?? '')?.[1] ?? '').trim();
  const draining =
    /@PreDestroy\b/.test(methodHeader) ||
    (/@Override\b/.test(methodHeader) && DRAIN_HOOKS.has(name));
  const blocking =
    [...outer, ...inner].some(({ header }) => /^synchronized\s*\(/.test(header)) ||
    CALLER_PAGES.test(methodHeader) ||
    CALLER_CLASSES.test(ownerOf(place) ?? '') ||
    /\bsynchronized\b/.test(methodHeader) ||
    LOCKED.test(text.slice(open, offset)) ||
    outer.some(({ header }) => /\bnew\s+[\w.$]*CacheLoader\b/.test(header));
  const polls =
    loop !== undefined &&
    (draining && condition !== ''
      ? true
      : (STOP_FLAG.test(condition) && onWorker(place, loop)) || boundedRetry(text, loop));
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
