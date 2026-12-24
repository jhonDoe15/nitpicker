import { lastOf } from '../../../../../../shared/lists/lists.mts';
import { textAt } from '../../../reuse/source/jvm-members.mts';
import { openerAt, partnerAt } from '../../hidden-fields/own-regions.mts';
import { frameAt } from '../../max-value-sums/source/source-file.mts';
import type { BareSource, SourceFile, Span } from '../../max-value-sums/sum-types.mts';
import type { Token } from '../../../reuse/jvm-reuse-types.mts';
import { isDiagnosticText, numericNames } from './context.mts';
import { isOperator, methodCalls, singleToken, stringValue } from '../calls.mts';
import type { MethodCall } from '../calls.mts';
import {
  constantNames,
  enumValueNames,
  isClassNameTokens,
  isConstantName,
  isConstantTokens,
  literalNames,
} from './safe-values.mts';

export type MarkupHit = {
  readonly line: number;
  readonly value: string;
  readonly owner: string | undefined;
};

type Numbers = ReadonlySet<string>;
type MarkupState = { readonly seen: Set<number>; readonly numbers: Numbers };
type Concatenation = { readonly span: Span; readonly bad: Span };

const TAGS =
  'a|b|body|br|button|code|div|em|form|h[1-6]|head|hr|html|i|iframe|img|input|label|li|link|meta|ol|' +
  'option|p|pre|script|section|select|small|span|strong|style|svg|table|tbody|td|textarea|th|thead|' +
  'title|tr|u|ul';
const MARKUP = new RegExp(`(?<![\\w)\\]])</?(?:${TAGS})(?=[\\s>/]|$|\\\\)`, 'u');
const OPTION_PLACEHOLDER = /--[\w-]+[ =]<[\w-]+>/gu;
const SAFE = /escape|encode|sanitize|html|quote|clean/iu;
const NUMBERS = /^(?:length|size|count|toInt|toLong|ordinal)$/u;
const TEMPLATE_PART = /\$\{([^}]*)\}|\$([\p{L}_][\p{L}\p{N}_]*)/gu;
const MAX_VALUE_LENGTH = 40;
const STOPS = new Set([',', ';', '=', 'return', '{', '}']);
const TEXT_VERBS = /%(?:\d+\$)?[-+# ,(\d]*(?:\.\d+)?([a-zA-Z%])/gu;

function isMarkupToken(token: Token | undefined): token is Token {
  return token?.kind === 'string' && MARKUP.test(token.text.replaceAll(OPTION_PLACEHOLDER, ''));
}

function isNumeric(only: Token | undefined, numbers: Numbers): boolean {
  return only !== undefined && (['number', 'char'].includes(only.kind) || numbers.has(only.text));
}

function namesSafely(tokens: readonly Token[]): boolean {
  return (
    isConstantTokens(tokens) ||
    isClassNameTokens(tokens) ||
    tokens.some(({ text }) => SAFE.test(text) || NUMBERS.test(text))
  );
}

function isSafeTokens(tokens: readonly Token[], numbers: Numbers): boolean {
  const only = tokens.length === 1 ? tokens[0] : undefined;
  if (only?.kind === 'string') {
    return (only.names?.length ?? 0) === 0;
  }
  return isNumeric(only, numbers) || namesSafely(tokens);
}

function operandsOf(source: BareSource, { from, to }: Span): Span[] {
  const operands: Span[] = [];
  let start = from;
  let resume = from;
  const { tokens } = source;
  for (const [offset, token] of tokens.slice(from, to).entries()) {
    const index = from + offset;
    if (index < resume) {
      continue;
    }
    if (isOperator(token, ['+']) && !textAt(tokens, index + 1).startsWith('+')) {
      operands.push({ from: start, to: index });
      start = index + 1;
    } else if (partnerAt(source, index) > index) {
      resume = partnerAt(source, index) + 1;
    }
  }
  return [...operands, { from: start, to }];
}

function expressionAround(source: BareSource, index: number): Span {
  const { tokens, opener } = source;
  const boundary = openerAt(source, index);
  const from = boundary + 1;
  const closing = boundary >= 0 ? partnerAt(source, boundary) : -1;
  const to = closing > boundary ? closing : tokens.length;
  function isStop(at: number): boolean {
    return STOPS.has(textAt(tokens, at)) && opener[at] === boundary;
  }
  const before = tokens.slice(from, index).findLastIndex((_, offset) => isStop(from + offset));
  const after = tokens.slice(index + 1, to).findIndex((_, offset) => isStop(index + 1 + offset));
  return {
    from: before === -1 ? Math.min(from, index) : from + before + 1,
    to: after === -1 ? Math.max(to, index + 1) : index + 1 + after,
  };
}

function concatenationFinding(
  source: BareSource,
  index: number,
  numbers: Numbers,
): Concatenation | undefined {
  const span = expressionAround(source, index);
  const operands = operandsOf(source, span);
  if (
    operands.length < 2 ||
    !operands.some(({ from, to }) => to - from === 1 && isMarkupToken(source.tokens[from]))
  ) {
    return undefined;
  }
  const bad = operands.find(
    (operand) =>
      !isSafeTokens(source.tokens.slice(operand.from, operand.to), numbers) &&
      operand.to - operand.from > 0,
  );
  return bad === undefined ? undefined : { span, bad };
}

function lastSegment(code: string): string {
  return lastOf(code.trim().replace(/\(\)$/u, '').split(/\??\./u), '');
}

function templateFinding(token: Token | undefined, numbers: Numbers): string | undefined {
  if (!isMarkupToken(token) || (token.names?.length ?? 0) === 0) {
    return undefined;
  }
  const parts = [...token.text.matchAll(TEMPLATE_PART)];
  const bad = parts.find(
    ([, code = '', name]) =>
      !numbers.has(name ?? code.trim()) &&
      !(name === undefined && code.includes('.') && isConstantName(lastSegment(code))) &&
      (name !== undefined || !(SAFE.test(code) || NUMBERS.test(lastSegment(code)))),
  );
  return bad === undefined ? undefined : (bad[1] ?? bad[2]);
}

function formatText(token: Token): string {
  const block = token.text.startsWith('"""') && (token.names?.length ?? 0) === 0;
  return block ? token.text : (stringValue(token) ?? '');
}

type Pattern = { readonly pattern: Token; readonly list: readonly Span[] };

function formatPattern(source: BareSource, call: MethodCall): Pattern | undefined {
  if (call.name === 'formatted') {
    const owner = source.tokens[call.dot - 1];
    return isMarkupToken(owner) ? { pattern: owner, list: call.args } : undefined;
  }
  const [format, ...values] = call.args;
  const only = format === undefined ? undefined : singleToken(source, format);
  return isMarkupToken(only) ? { pattern: only, list: values } : undefined;
}

function formatFindings(
  source: BareSource,
  call: MethodCall,
  numbers: Numbers,
): { line: number; value: string }[] {
  const format = formatPattern(source, call);
  if (format === undefined) {
    return [];
  }
  const verbs = [...formatText(format.pattern).matchAll(TEXT_VERBS)].filter(
    ([, verb]) => verb !== '%' && verb !== 'n',
  );
  return verbs.flatMap(([, verb], position) => {
    const argument = format.list[position];
    if (argument === undefined || !'sS'.includes(String(verb))) {
      return [];
    }
    const tokens = source.tokens.slice(argument.from, argument.to);
    const value = tokens.map(({ text }) => text).join('');
    return isSafeTokens(tokens, numbers)
      ? []
      : [{ line: call.line, value: value.slice(0, MAX_VALUE_LENGTH) }];
  });
}

function ownerAt(source: SourceFile, at: number): string | undefined {
  return frameAt(source, at)?.name;
}

function markupFindings(
  source: SourceFile,
  [index, token]: readonly [number, Token],
  { seen, numbers }: MarkupState,
): MarkupHit[] {
  const owner = ownerAt(source, index);
  const found: MarkupHit[] = [];
  const template = source.kotlin ? templateFinding(token, numbers) : undefined;
  if (template !== undefined) {
    found.push({ line: token.line, value: template.slice(0, MAX_VALUE_LENGTH), owner });
  }
  const concat = concatenationFinding(source, index, numbers);
  if (concat !== undefined && !seen.has(concat.span.from)) {
    seen.add(concat.span.from);
    const words = source.tokens.slice(concat.bad.from, concat.bad.to).map(({ text }) => text);
    found.push({ line: token.line, value: words.join('').slice(0, MAX_VALUE_LENGTH), owner });
  }
  return found;
}

function formatMarkup(source: SourceFile, numbers: Numbers): MarkupHit[] {
  return methodCalls(source, ['format', 'formatted'])
    .filter((call) => !isDiagnosticText(source, call.open))
    .flatMap((call) =>
      formatFindings(source, call, numbers).map((hit) => ({
        ...hit,
        owner: ownerAt(source, call.open),
      })),
    );
}

export function findUnescapedMarkup(source: SourceFile): MarkupHit[] {
  const numbers = new Set([
    ...numericNames(source),
    ...literalNames(source),
    ...enumValueNames(source),
    ...constantNames(source),
  ]);
  const state: MarkupState = { seen: new Set<number>(), numbers };
  const candidates = [...source.tokens.entries()].filter(
    ([index, token]) =>
      token.kind === 'string' && isMarkupToken(token) && !isDiagnosticText(source, index),
  );
  const found = candidates.flatMap((candidate) => markupFindings(source, candidate, state));
  return [...found, ...formatMarkup(source, state.numbers)];
}
