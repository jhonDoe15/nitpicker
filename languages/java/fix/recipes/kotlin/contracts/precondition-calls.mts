import {
  closingIndex,
  literalAt,
  splitArguments,
} from '../../../../adapters/kotlin/scan/kotlin-source.mts';
import { escapeRegExp } from '../../../../../../shared/paths/glob.mts';
import type { ScannedKotlin } from '../shared/kotlin-scan.mts';

type ThrowCall = { readonly end: number; readonly message: string | undefined };

type Guard = {
  readonly start: number;
  readonly end: number;
  readonly condition: readonly [number, number];
  readonly message: string | undefined;
};

const SHADOWABLE = ['require', 'check', 'error', 'requireNotNull', 'checkNotNull'];

export function shadowsStandardCalls(code: string): boolean {
  const declared = new RegExp(
    String.raw`\bfun\s+(?:[\w.<>?]+\.)?(?:${SHADOWABLE.join('|')})\s*[(<]`,
  );
  const imported = new RegExp(
    String.raw`^\s*import\s+[\w.]+\.(?:${SHADOWABLE.join('|')})\s*$`,
    'm',
  );
  const names = SHADOWABLE.join('|');
  const variable = new RegExp(String.raw`\b(?:val|var)\s+(?:${names})\b`);
  const parameter = new RegExp(String.raw`[(,]\s*(?:(?:vararg|val|var)\s+)?(?:${names})\s*:`);
  const lambdaParameter = new RegExp(String.raw`[{,]\s*(?:${names})\s*(?:,[\w\s,]*)?->`);
  return [declared, imported, variable, parameter, lambdaParameter].some((shadow) =>
    shadow.test(code),
  );
}

export function shadowsException(code: string, name: string): boolean {
  const foreign = new RegExp(
    String.raw`^\s*import\s+(?!java\.lang\.|kotlin\.)[\w.]+\.${escapeRegExp(name)}\b`,
    'm',
  );
  return (
    new RegExp(String.raw`\b(?:class|typealias)\s+${escapeRegExp(name)}\b`).test(code) ||
    foreign.test(code)
  );
}

function literalMessage(
  scanned: ScannedKotlin,
  argument: { readonly start: number; readonly end: number },
): string | undefined {
  const written = scanned.source.slice(argument.start, argument.end);
  const message = written.trim();
  const start = argument.start + written.search(/\S/u);
  const literal = literalAt(scanned, start);
  return literal?.end === start + message.length ? message : undefined;
}

export function throwCall(
  scanned: ScannedKotlin,
  from: number,
  exceptionName: string,
): ThrowCall | undefined {
  const { code } = scanned;
  const head = new RegExp(
    String.raw`^throw\s+(?:java\.lang\.)?${escapeRegExp(exceptionName)}\s*\(`,
    'u',
  ).exec(code.slice(from));
  if (head === null) {
    return undefined;
  }
  const open = from + head[0].length - 1;
  const { close, parts } = splitArguments(code, open);
  if (close >= code.length || parts.length > 1) {
    return undefined;
  }
  const [argument] = parts;
  if (argument === undefined) {
    return { end: close + 1, message: undefined };
  }
  const message = literalMessage(scanned, argument);
  return message === undefined ? undefined : { end: close + 1, message };
}

function onlyBlanks(source: string, from: number, to: number): boolean {
  return source.slice(from, to).replaceAll(/[;{}]/gu, '').trim() === '';
}

function startsStatement(code: string, lineStart: number, index: number): boolean {
  const before = code.slice(lineStart, index).trim();
  return before === '' || before.endsWith('{') || before.endsWith(';');
}

function bodyOf(scanned: ScannedKotlin, close: number): RegExpExecArray | undefined {
  const { code, source } = scanned;
  const body = /^\s*(\{\s*)?(?=throw\b)/u.exec(code.slice(close + 1));
  return body !== null && onlyBlanks(source, close + 1, close + 1 + body[0].length)
    ? body
    : undefined;
}

function tailEnd(scanned: ScannedKotlin, thrown: ThrowCall, braced: boolean): number | undefined {
  const { code, source } = scanned;
  const tail = (braced ? /^(?:[ \t]*;)?\s*\}/u : /^(?:[ \t]*;(?=[ \t]*(?:\n|$)))?/u).exec(
    code.slice(thrown.end),
  );
  return tail !== null && onlyBlanks(source, thrown.end, thrown.end + tail[0].length)
    ? thrown.end + tail[0].length
    : undefined;
}

function guardAt(
  scanned: ScannedKotlin,
  match: RegExpExecArray,
  exceptionName: string,
): readonly Guard[] {
  const { code } = scanned;
  const lineStart = code.lastIndexOf('\n', match.index) + 1;
  const open = match.index + match[0].length - 1;
  const close = closingIndex(code, open);
  if (!startsStatement(code, lineStart, match.index) || close >= code.length) {
    return [];
  }
  const body = bodyOf(scanned, close);
  if (body === undefined) {
    return [];
  }
  const thrown = throwCall(scanned, close + 1 + body[0].length, exceptionName);
  const end = thrown === undefined ? undefined : tailEnd(scanned, thrown, body[1] !== undefined);
  return thrown === undefined || end === undefined || /^[\s;]*else\b/u.test(code.slice(end))
    ? []
    : [{ start: match.index, end, condition: [open + 1, close], message: thrown.message }];
}

export function ifThrows(scanned: ScannedKotlin, exceptionName: string): Guard[] {
  return [...scanned.code.matchAll(/(?<![\w.])if\s*\(/gu)].flatMap((match) =>
    guardAt(scanned, match, exceptionName),
  );
}

const OPERATOR = /===|!==|==|!=|&&|\|\||<=|>=|[<>]|\?:|(?<!\w)!?(?:in|is|as)\b/gu;
const FLIPPED: Readonly<Record<string, string>> = {
  is: '!is',
  '!is': 'is',
  in: '!in',
  '!in': 'in',
  '==': '!=',
  '!=': '==',
  '===': '!==',
  '!==': '===',
};
const CHAIN = /^[A-Za-z_]\w*(?:(?:\?\.|\.)[A-Za-z_]\w*)*(?:!!)?$/u;
const HIDDEN = '\u0000';

function topLevel(code: string): string {
  let depth = 0;
  return Array.from(code)
    .map((character) => {
      if ('([{'.includes(character)) {
        depth += 1;
        return HIDDEN;
      }
      if (')]}'.includes(character)) {
        depth -= 1;
        return HIDDEN;
      }
      return depth === 0 ? character : HIDDEN;
    })
    .join('');
}

type Negation = { readonly text: string; readonly code: string; readonly flat: string };

function withoutNegation({ text, code, flat }: Negation, bare: boolean) {
  const group = /^!\s*\(/u.exec(text);
  if (group !== null && closingIndex(code.trim(), group[0].length - 1) === text.length - 1) {
    return text.slice(group[0].length, -1).trim();
  }
  return bare && flat.startsWith('!') && CHAIN.test(flat.slice(1).trim())
    ? text.slice(1).trim()
    : undefined;
}

export function negated(source: string, code: string): string {
  const text = source.trim();
  const top = topLevel(code.trim());
  const flat = top.replaceAll(HIDDEN, '');
  const operators = [...top.matchAll(OPERATOR)];
  const removed = withoutNegation({ text, code, flat }, operators.length === 0);
  if (removed !== undefined) {
    return removed;
  }
  if (operators.length === 0 && CHAIN.test(flat)) {
    return `!${text}`;
  }
  const [only] = operators;
  const flipped = operators.length === 1 && only !== undefined ? FLIPPED[only[0]] : undefined;
  if (only !== undefined && flipped !== undefined) {
    const { 0: token, index } = only;
    return `${text.slice(0, index)}${flipped}${text.slice(index + token.length)}`;
  }
  return `!(${text})`;
}

const NULL_CHAIN = /^\s*([A-Za-z_]\w*(?:\.[A-Za-z_]\w*)*)\s*==\s*null\s*$/u;

export function nullCheckedChain(condition: string): string | undefined {
  return NULL_CHAIN.exec(condition)?.[1];
}
