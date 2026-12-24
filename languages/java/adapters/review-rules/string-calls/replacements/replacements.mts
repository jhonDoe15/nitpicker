import { textAt } from '../../../reuse/source/jvm-members.mts';
import { partnerAt } from '../../hidden-fields/own-regions.mts';
import { frameAt } from '../../max-value-sums/source/source-file.mts';
import type { BareSource, SourceFile, Span } from '../../max-value-sums/sum-types.mts';
import type { Token } from '../../../reuse/jvm-reuse-types.mts';
import { numericNames } from '../html/context.mts';
import { isOperator, methodCalls, singleToken, stringValue } from '../calls.mts';
import type { MethodCall } from '../calls.mts';

export type ReplacementHit = {
  readonly line: number;
  readonly method: string;
  readonly value: string;
  readonly owner: string | undefined;
};

type Names = ReadonlySet<string>;

const CONSTANT_NAME = /^[A-Z][A-Z0-9_]*$/u;
const SAFE_NAME = /quoteReplacement|escapeReplacement|escape|quote/iu;
const REGEX = 'Regex';
const REPLACE_FIRST = 'replaceFirst';
const REGEX_ENTRY = new Set([REGEX, 'toRegex']);
const SHAPED_LENGTH = 4;
const METHOD_FROM_END = -3;
const DOT_FROM_END = -4;
const OPEN_FROM_END = -2;
const VALUE_LENGTH = 40;
const NAME_READS = new Set(['name']);
const ENUM_READS = new Set(['name', 'value', 'getValue']);
const SCAN_AHEAD = 14;

function isLiteralArgument(source: BareSource, { from, to }: Span): boolean {
  return source.tokens.slice(from, to).every((token) => {
    if (token.kind === 'string') {
      return stringValue(token) !== undefined || token.text.startsWith('"""');
    }
    return (
      isOperator(token, ['+', '.', '(', ')']) ||
      token.kind === 'number' ||
      (token.kind === 'identifier' &&
        (CONSTANT_NAME.test(token.text) || /^[A-Z]\w*$/u.test(token.text)))
    );
  });
}

function isFunctionArgument(source: BareSource, { from, to }: Span): boolean {
  return source.tokens
    .slice(from, to)
    .some((token) => isOperator(token, ['->', '::', '{']) || token.text === 'fun');
}

function isQuoted(source: BareSource, { from, to }: Span): boolean {
  return source.tokens.slice(from, to).some((token) => SAFE_NAME.test(token.text));
}

function isEnumText(source: BareSource, { from, to }: Span): boolean {
  const { tokens } = source;
  const call = tokens.slice(from, to);
  const shaped =
    call.length >= SHAPED_LENGTH &&
    call.at(DOT_FROM_END)?.text === '.' &&
    call.at(OPEN_FROM_END)?.text === '(';
  const last = String(call.at(METHOD_FROM_END)?.text);
  const reads = tokens.some(({ text }) => text === 'enum') ? ENUM_READS : NAME_READS;
  return shaped && reads.has(last);
}

const TEMPLATE_NAME = /\$\{\s*(\w+)\s*\}|\$(\w+)/gu;

function isPlainToken(token: Token | undefined, numbers: Names): boolean {
  return (
    token !== undefined &&
    (['number', 'char'].includes(token.kind) ||
      numbers.has(token.text) ||
      stringValue(token) !== undefined)
  );
}

function isNumericTemplate(source: BareSource, target: Span, numbers: Names): boolean {
  const only = singleToken(source, target);
  return (
    only?.kind === 'string' &&
    (only.names?.length ?? 0) > 0 &&
    [...only.text.matchAll(TEMPLATE_NAME)].every(([, braced, bare]) =>
      numbers.has(String(braced ?? bare)),
    )
  );
}

function isNumericFormat(source: BareSource, target: Span): boolean {
  const { tokens } = source;
  const numbers = numericNames(source);
  const last = target.to - 1;
  const call = methodCalls(source, ['format', 'formatted']).find(
    ({ close, dot }) => close === last && dot >= target.from,
  );
  if (call === undefined) {
    return isNumericTemplate(source, target, numbers);
  }
  const values = call.name === 'format' ? call.args.slice(1) : call.args;
  return values.every(({ from, to }) => to - from === 1 && isPlainToken(tokens[from], numbers));
}

function isRegexDeclaration(tokens: BareSource['tokens'], index: number): boolean {
  const next = textAt(tokens, index + 1);
  if (next === ':') {
    return textAt(tokens, index + 2) === REGEX;
  }
  return (
    next === '=' &&
    tokens
      .slice(index + 2, index + SCAN_AHEAD)
      .some((later, offset, rest) => REGEX_ENTRY.has(later.text) && rest[offset + 1]?.text === '(')
  );
}

function regexNames(source: BareSource): Set<string> {
  const { tokens } = source;
  return new Set(
    tokens.flatMap(({ kind, text }, index) =>
      kind === 'identifier' && isRegexDeclaration(tokens, index) ? [text] : [],
    ),
  );
}

function receiverText(source: BareSource, call: MethodCall): string {
  const before = source.tokens[call.dot - 1];
  return before?.kind === 'identifier' ? before.text : '';
}

function isMatcherReceiver(source: BareSource, call: MethodCall): boolean {
  const { tokens, partner } = source;
  const before = tokens[call.dot - 1];
  if (before?.kind === 'identifier') {
    return /matcher/iu.test(before.text);
  }
  const open = isOperator(before, [')']) ? partnerAt(source, call.dot - 1) : -1;
  return open > 0 && textAt(tokens, open - 1) === 'matcher';
}

function kotlinRegexArgument(source: BareSource, names: Names, { from, to }: Span): boolean {
  const first = source.tokens.slice(from, to);
  const direct = first[0]?.text === REGEX || first.some((token) => token.text === 'toRegex');
  return direct || (first.length === 1 && names.has(textAt(first, 0)));
}

function javaTargets(source: BareSource, call: MethodCall): Span | undefined {
  const { name, args } = call;
  if (args.length === 2 && (name === 'replaceAll' || name === REPLACE_FIRST)) {
    return args[1];
  }
  return args.length === 1 && name !== REPLACE_FIRST && isMatcherReceiver(source, call)
    ? args[0]
    : undefined;
}

function kotlinTargets(source: BareSource, names: Names, call: MethodCall): Span | undefined {
  const { name, args } = call;
  const [pattern, replacement] = args;
  if (name !== 'replace' && name !== REPLACE_FIRST) {
    return undefined;
  }
  if (args.length === 2 && pattern !== undefined && kotlinRegexArgument(source, names, pattern)) {
    return replacement;
  }
  return args.length === 2 && names.has(receiverText(source, call)) ? replacement : undefined;
}

export function findExpandingReplacements(source: SourceFile): ReplacementHit[] {
  const names = source.kotlin ? regexNames(source) : new Set<string>();
  return methodCalls(source, ['replaceAll', REPLACE_FIRST, 'replace']).flatMap((call) => {
    const target = source.kotlin ? kotlinTargets(source, names, call) : javaTargets(source, call);
    if (
      target === undefined ||
      isLiteralArgument(source, target) ||
      isFunctionArgument(source, target) ||
      isQuoted(source, target) ||
      isEnumText(source, target) ||
      isNumericFormat(source, target)
    ) {
      return [];
    }
    const text = source.tokens
      .slice(target.from, target.to)
      .map(({ text: word }) => word)
      .join('');
    return [
      {
        line: call.line,
        method: call.name,
        value: text.slice(0, VALUE_LENGTH),
        owner: frameAt(source, call.open)?.name,
      },
    ];
  });
}
