import { LOG_AND_RETHROW } from '../../../../catalog/kotlin/rules/source-rule-names.mts';
import { isFailureCall } from '../../../../source/loggers.mts';
import { escapeRegExp } from '../typed/typed-scan.mts';
import { closingIndex, enclosingOpen, splitArguments } from '../kotlin-source.mts';
import { logCalls } from '../log-calls.mts';
import type { ReportedCall } from '../log-calls.mts';
import type { Scanned } from '../typed/scan-shapes.mts';

type Handler = { open: number; close: number; name: string };

const CATCH = /\bcatch\s*\(\s*([A-Za-z_]\w*|`[^`]+`)\s*:[^)]*\)\s*\{/g;
const STATEMENT_START = /[\n;{]\s*$/;
const THROW = /(?<![\w.])throw\b/g;
const CALLED = /^\s*[\w.]+\s*\(/;

const MESSAGE =
  'Log it once: throw with the cause and let the handler that deals with it log it, or log it here and handle it (a fallback or an error response) without throwing. This catch logs the failure and then throws it, so one failure is reported twice: here and again where it is finally handled. A debug or trace log is fine.';

function nameIn(text: string, name: string): boolean {
  return new RegExp(String.raw`(?<![\w.$])${escapeRegExp(name)}\b`).test(text);
}

function mentions(scanned: Scanned, call: ReportedCall, name: string): boolean {
  const interpolated = new RegExp(String.raw`\$${escapeRegExp(name)}\b`);
  return (
    nameIn(scanned.contextCode.slice(call.start, call.end), name) ||
    scanned.literals.some(
      (literal) =>
        literal.template &&
        literal.start >= call.start &&
        literal.end <= call.end &&
        interpolated.test(literal.text),
    )
  );
}

function isCause(code: string, part: { start: number; end: number }, name: string): boolean {
  const value = code
    .slice(part.start, part.end)
    .replace(/^\s*\w+\s*=\s*/, '')
    .replace(/\s+as\??\s+[\w.<>?]+\s*$/, '')
    .trim();
  return value === name;
}

function throwsCause(code: string, from: number, to: number, name: string): boolean {
  const rest = code.slice(from, to);
  if (CALLED.test(rest)) {
    const open = from + rest.indexOf('(');
    return splitArguments(code, open).parts.some((part) => isCause(code, part, name));
  }
  const bare = String.raw`^\s*${escapeRegExp(name)}\s*(?:as\??\s+[\w.<>?]+\s*)?(?:$|[\n;}])`;
  return new RegExp(bare).test(rest);
}

function rethrowsAfter(code: string, call: ReportedCall, handler: Handler): boolean {
  const { open, close, name } = handler;
  return [...code.slice(call.end, close).matchAll(THROW)].some((match) => {
    const index = call.end + match.index;
    return (
      STATEMENT_START.test(code.slice(0, index)) &&
      enclosingOpen(code, index) === open &&
      throwsCause(code, index + match[0].length, close, name)
    );
  });
}

function handlers(code: string): Handler[] {
  return [...code.matchAll(CATCH)].flatMap((match) => {
    const name = (match[1] ?? '').replaceAll('`', '');
    const open = match.index + match[0].length - 1;
    const close = closingIndex(code, open);
    return name === '_' || close === -1 ? [] : [{ open, close, name }];
  });
}

export function logAndRethrow(scanned: Scanned): { rule: string; offset: number }[] {
  const { code, source } = scanned;
  const calls = logCalls(code).filter(({ method, arguments: parts }) =>
    isFailureCall({
      level: method,
      args: parts.map((part) => source.slice(part.start, part.end)),
    }),
  );
  return handlers(code).flatMap((handler) => {
    const logged = calls.find(
      (call) =>
        call.start > handler.open &&
        call.end < handler.close &&
        enclosingOpen(code, call.start) === handler.open &&
        STATEMENT_START.test(code.slice(0, call.start)) &&
        mentions(scanned, call, handler.name) &&
        rethrowsAfter(code, call, handler),
    );
    return logged === undefined ? [] : [{ rule: LOG_AND_RETHROW, offset: logged.start }];
  });
}

export const kotlinSourceRules = {
  messages: { [LOG_AND_RETHROW]: MESSAGE },
  main: [logAndRethrow],
};
