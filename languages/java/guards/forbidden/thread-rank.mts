import { textOf } from '../../../../shared/values/readers.mts';
import { closing } from './java-source.mts';
import type { ForbiddenUse, TextOf } from './forbidden-types.mts';

/**
 * Ranks `new-thread` and `thread-sleep` uses by where they sit in the blanked source. A thread
 * started once at startup and a sleep that paces a polling, worker or bounded retry loop get a note
 * that does not fail the change; every other use, and every use the source cannot place, keeps
 * failing it. The enclosing blocks come from brace matching on the blanked text: no parser needed.
 */
type Block = { readonly header: string };
type Method = { readonly header: string; readonly name: string; readonly parameters: string };
type Place = {
  readonly inner: readonly Block[];
  readonly method?: Method;
  readonly outer: readonly Block[];
};

const LOOP = /^(?:[\w$]+\s*:\s*)?(?:for|while)\s*\(|^do$/;
const POLL = /^(?:do$|while\s*\()/;
const DEFERRED = /->$|\bnew\s+[\w.$<>?,\s]+\([^()]*\)$/;
const METHOD = /([\w$]+)\s*\(([^()]*)\)\s*(?:throws\s+[\w.$,\s]+)?$/;
const TYPE = /\b(?:class|enum|record)\s+([\w$]+)/;
const NOT_METHODS = new Set(['if', 'for', 'while', 'switch', 'catch', 'synchronized', 'try']);
const STARTUP_HOOKS = new Set([
  'afterPropertiesSet',
  'contextInitialized',
  'onApplicationStart',
  'onStartup',
  'start',
]);
const CALLER_PAGES = /@(?:\w+Mapping|GET|POST|PUT|DELETE|PATCH|Path|Transactional)\b/;
const CALLS: Readonly<Record<string, RegExp>> = {
  'new-thread': /\b(?:start|startVirtualThread)\s*\(/,
  'thread-sleep': /\bsleep\s*\(/,
};
const CALLER_HOPS = 2;
const RETRY_LIMIT = 10;
const STARTUP_NOTE = 'Started once at startup, so this is a note, not a failure.';
const PACING_NOTE =
  'It paces a polling, worker or bounded retry loop, so this is a note, not a failure.';

/** The blocks open at `offset`, each with the text from the statement boundary to its brace. */
function blocksAt(text: string, offset: number): Block[] {
  const blocks: Block[] = [];
  let boundary = 0;
  let depth = 0;
  for (let at = 0; at < offset; at += 1) {
    const character = text.charAt(at);
    depth += { '(': 1, ')': -1 }[character] ?? 0;
    if (character === '{') {
      blocks.push({ header: text.slice(boundary, at).trim() });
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
  const declared = match !== null && !NOT_METHODS.has(name) && !DEFERRED.test(header);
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
    outer: blocks.slice(0, Math.max(at, 0)),
    ...(at < 0 ? {} : { method: methodOf(header) ?? { header, name: '<init>', parameters: '' } }),
  };
}

function runsOnce(text: string, offset: number, { inner }: Place): boolean {
  const repeated = inner.some(({ header }) => LOOP.test(header) || DEFERRED.test(header));
  return !repeated && !inExpressionLambda(text, offset);
}

function isStartup(text: string, { method, outer }: Place, hops: number): boolean {
  const { header = '', name = '', parameters = '' } = method ?? {};
  const owner = textOf(
    TYPE.exec([...outer].reverse().find((block) => TYPE.test(block.header))?.header ?? '')?.[1],
  );
  const hook =
    name === '<init>' ||
    name === owner ||
    (name === 'main' && /\bstatic\b/.test(header)) ||
    /@PostConstruct\b/.test(header) ||
    (/@Override\b/.test(header) && STARTUP_HOOKS.has(name) && parameters === '');
  return (
    hook || (hops > 0 && /\bprivate\b/.test(header) && calledOnlyAtStartup(text, name, hops - 1))
  );
}

/** Whether every call of the private method `name` in the file runs once, in startup code. */
function calledOnlyAtStartup(text: string, name: string, hops: number): boolean {
  const calls = [...text.matchAll(new RegExp(String.raw`(?<![\w$.])${name}\s*\(`, 'g'))]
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

function boundedRetry(text: string, header: string): boolean {
  const limit = textOf(/^for\s*\([^;]*;[^;<]*<=?\s*([\w$]+)\s*;/.exec(header)?.[1]);
  const value = /^\d+$/.test(limit)
    ? limit
    : new RegExp(String.raw`\b${limit}\s*=\s*(\d+)\s*;`).exec(text)?.[1];
  return limit !== '' && Number(value ?? Number.NaN) <= RETRY_LIMIT;
}

function paces(text: string, offset: number, { inner, method, outer }: Place): boolean {
  const loop =
    [...inner].reverse().find(({ header }) => LOOP.test(header) || DEFERRED.test(header))?.header ??
    '';
  const methodHeader = method?.header ?? '';
  const blocking =
    [...outer, ...inner].some(({ header }) => /^synchronized\s*\(/.test(header)) ||
    CALLER_PAGES.test(methodHeader) ||
    /\bsynchronized\b/.test(methodHeader) ||
    outer.some(({ header }) => /\bnew\s+[\w.$]*CacheLoader\b/.test(header));
  const polls = POLL.test(loop) || boundedRetry(text, loop);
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
