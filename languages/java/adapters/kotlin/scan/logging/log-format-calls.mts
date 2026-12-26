import { escapeRegExp } from '../../../../../../shared/paths/glob.mts';
import { isLoggerName, loggerNames } from '../../../../source/loggers.mts';
import { splitArguments } from '../kotlin-source.mts';
import type { Scanned } from '../typed/scan-shapes.mts';
import type { Span } from '../typed/rule-shapes.mts';
import type { ApiEntry, FileContext, FormatCall, RawCall } from './log-format-types.mts';
import { present } from '../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';

const LEVELS = ['trace', 'debug', 'info', 'warn', 'error', 'fatal'];
const JBOSS_PRINTF = new Set([...LEVELS.map((level) => `${level}f`), 'logf']);
const JBOSS_MESSAGE = new Set([...LEVELS.map((level) => `${level}v`), 'logv']);
const LOG4J_METHODS = new Set([...LEVELS, 'log']);
const JBOSS_IMPORT =
  /^[ \t]*import\s+(?:org\.jboss\.logging\.(?:Logger|BasicLogger|\*)|io\.quarkus\.logging\.(?:Log|\*))[ \t]*$/mu;
const JUL_IMPORT = /^[ \t]*import\s+java\.util\.logging\.(?:Level|\*)[ \t]*$/mu;
const LOG4J_IMPORT =
  /^[ \t]*import\s+org\.apache\.logging\.log4j\.(?:Logger|LogManager|Level|\*)[ \t]*$/mu;
const LOG4J_LEVEL_IMPORT = /^[ \t]*import\s+org\.apache\.logging\.log4j\.(?:Level|\*)[ \t]*$/mu;
const CALL = /\b([A-Za-z_]\w*)\s*\??\.\s*([a-z]\w*)\s*\(/gu;
const FORMATTER_FACTORY = String.raw`(?:org\.apache\.logging\.log4j\.)?LogManager\s*\.\s*getFormatterLogger\s*\(`;
const FORMATTER = new RegExp(
  String.raw`\b(?:val|var)\s+([A-Za-z_]\w*)\b[^=\n]*=\s*${FORMATTER_FACTORY}`,
  'gu',
);
const JUL_LEVEL = /^(?:java\.util\.logging\.)?Level\.[A-Z]+$/u;
const LOG4J_LEVEL = /^(?:org\.apache\.logging\.log4j\.)?Level\.[A-Z]+$/u;
const JBOSS_LEVEL = /^(?:(?:org\.jboss\.logging\.)?Logger\.)?Level\.[A-Z]+$/u;
const MARKER =
  /^(?:MarkerManager\s*\.\s*getMarker\s*\(.*\)|(?:[A-Za-z_]\w*)?[mM]arker|MARKER|[A-Z_]*_MARKER)$/su;
export const IDENTIFIER = /^[A-Za-z_]\w*$/u;
const THROWABLE_CONSTRUCTOR = /^(?:[\w.]+\.)?[A-Z]\w*(?:Exception|Error|Throwable)\s*\(/u;
const THROWABLE_TYPE = /^(?:[\w.]+\.)?\w*(?:Exception|Error|Throwable)$/u;
const LOG4J_PREFIXES = [LOG4J_LEVEL, MARKER];
const LOG4J_PREFIX_LIMIT = 2;
const JUL_ARITY: Readonly<Record<string, number>> = { log: 3, logp: 5 };
const JUL_FORMAT: Readonly<Record<string, number>> = { log: 1, logp: 3 };
const FQCN_FORMAT = 3;

export function declaredTypes(code: string, name: string): Set<string> {
  const typed = new RegExp(
    String.raw`(?<![\w.])${escapeRegExp(name)}\s*:\s*([\w.]+)(?:<[^>]*>)?\??(?![\w.<])`,
    'gu',
  );
  return new Set([...code.matchAll(typed)].map(([, type]) => present(type)));
}

export function soleType(code: string, name: string): string | undefined {
  const typed = new RegExp(
    String.raw`(?<![\w.])${escapeRegExp(name)}\s*:\s*([\w.]+)\??(?![\w.<])`,
    'gu',
  );
  const untyped = new RegExp(
    String.raw`\b(?:va[lr]\s+${escapeRegExp(name)}\s*=|for\s*\(\s*${escapeRegExp(name)}\s+in\b|${escapeRegExp(name)}\s*->)`,
    'u',
  );
  const matches = [...code.matchAll(typed)];
  return matches.length === 1 && !untyped.test(code) ? matches[0]?.[1] : undefined;
}

export function isThrowable(code: string, text: string): boolean {
  if (THROWABLE_CONSTRUCTOR.test(text)) {
    return true;
  }
  if (!IDENTIFIER.test(text)) {
    return false;
  }
  const types = [...declaredTypes(code, text)];
  return types.length > 0 && types.every((type) => THROWABLE_TYPE.test(type));
}

function partText(scanned: Scanned, part: Span): string {
  return scanned.source.slice(part.start, part.end).trim();
}

function throwableAt(code: string, texts: string[], index: number): boolean {
  return isThrowable(code, texts[index] ?? '');
}

function levelledFormat(code: string, texts: string[]): number {
  if (JBOSS_LEVEL.test(texts[0] ?? '')) {
    return throwableAt(code, texts, 1) ? 2 : 1;
  }
  return JBOSS_LEVEL.test(texts[1] ?? '') && throwableAt(code, texts, 2) ? FQCN_FORMAT : -1;
}

function jbossFormat(code: string, method: string, texts: string[]): number {
  if (!method.startsWith('log')) {
    return throwableAt(code, texts, 0) ? 1 : 0;
  }
  return levelledFormat(code, texts);
}

function log4jFormat(texts: string[]): number {
  const leading = texts.slice(0, LOG4J_PREFIX_LIMIT);
  const index = leading.findIndex((text) => !LOG4J_PREFIXES.some((pattern) => pattern.test(text)));
  return index === -1 ? leading.length : index;
}

function jbossApi(context: FileContext, method: string): ApiEntry | undefined {
  const printf = JBOSS_PRINTF.has(method);
  return context.jboss && (printf || JBOSS_MESSAGE.has(method))
    ? { api: 'jboss', printf, formats: true }
    : undefined;
}

function log4jApi(context: FileContext, { receiver, method }: RawCall): ApiEntry | undefined {
  if (method === 'printf' && context.log4j) {
    return { api: 'log4j', printf: true, formats: true };
  }
  return LOG4J_METHODS.has(method) && context.formatters.has(receiver)
    ? { api: 'log4j', printf: true, formats: false }
    : undefined;
}

function julApi(context: FileContext, call: RawCall): ApiEntry | undefined {
  return context.jul &&
    call.parts.length === JUL_ARITY[call.method] &&
    JUL_LEVEL.test(present(call.texts[0]))
    ? { api: 'jul', printf: false, formats: true }
    : undefined;
}

function apiOf(context: FileContext, call: RawCall): ApiEntry | undefined {
  return jbossApi(context, call.method) ?? log4jApi(context, call) ?? julApi(context, call);
}

function formatIndex(scanned: Scanned, entry: ApiEntry, call: RawCall): number {
  if (entry.api === 'jul') {
    return Number(JUL_FORMAT[call.method]);
  }
  return entry.api === 'jboss'
    ? jbossFormat(scanned.code, call.method, call.texts)
    : log4jFormat(call.texts);
}

function fileContext(scanned: Scanned): FileContext {
  const { code } = scanned;
  return {
    jboss: JBOSS_IMPORT.test(code),
    jul: JUL_IMPORT.test(code) && !LOG4J_LEVEL_IMPORT.test(code),
    log4j: LOG4J_IMPORT.test(code),
    formatters: new Set([...code.matchAll(FORMATTER)].map(([, name]) => present(name))),
    declared: loggerNames(code),
  };
}

export function formatCalls(scanned: Scanned): FormatCall[] {
  const context = fileContext(scanned);
  if (!(context.jboss || context.jul || context.log4j)) {
    return [];
  }
  return [...scanned.code.matchAll(CALL)].flatMap((match) => {
    const [, receiver = '', method = ''] = match;
    if (!(isLoggerName(receiver, context.declared) || context.formatters.has(receiver))) {
      return [];
    }
    const { parts } = splitArguments(scanned.code, match.index + match[0].length - 1);
    const call: RawCall = {
      receiver,
      method,
      parts,
      texts: parts.map((part) => partText(scanned, part)),
    };
    const entry = apiOf(context, call);
    const index = entry === undefined ? -1 : formatIndex(scanned, entry, call);
    const format = parts[index];
    if (entry === undefined || index < 0 || format === undefined) {
      return [];
    }
    return [
      {
        ...entry,
        method,
        start: match.index,
        format,
        rest: call.texts.slice(index + 1),
        restParts: parts.slice(index + 1),
      },
    ];
  });
}
