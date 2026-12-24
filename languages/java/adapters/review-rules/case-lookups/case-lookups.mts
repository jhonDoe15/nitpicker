import { textAt } from '../../reuse/source/jvm-members.mts';
import { partnerAt } from '../max-value-sums/source/positions.mts';
import { CASE_LOOKUP_RULE } from '../../../catalog/rules/review-rule-names.mts';
import { frameAt, splitTopLevel } from '../max-value-sums/source/source-file.mts';
import { methodCalls, shortText, textOf } from '../token-calls/calls.mts';
import type { TokenCall } from '../token-calls/calls.mts';
import { initializerOf, literalText } from '../affix-boundaries/boundaries.mts';
import type { BareSource, Frame, SourceFile, Span } from '../max-value-sums/sum-types.mts';
import type { MinedItem, MinedRule } from '../review-types.mts';

type Normalized = { readonly casing: string; readonly inner: Span };
type Scope = {
  readonly frame: Frame | undefined;
  readonly receiverText: string;
  readonly key: Span;
};

export const CASE_LOOKUP_EXCEPTION_RULE = `pmd/${CASE_LOOKUP_RULE}`;

const LOWER = 'lower';
const UPPER = 'upper';
const NORMALIZERS = new Map([
  ['toLowerCase', LOWER],
  ['toLocaleLowerCase', LOWER],
  ['lowercase', LOWER],
  ['toUpperCase', UPPER],
  ['toLocaleUpperCase', UPPER],
  ['uppercase', UPPER],
]);
const LOOKUPS = new Set(['contains', 'get', 'containsKey', 'indexOf', 'remove']);
const FILLS = new Set(['add', 'put', 'set']);
const LITERAL_FACTORIES = new Set([
  'Set',
  'List',
  'Arrays',
  'of',
  'asList',
  'new',
  'HashSet',
  'ArrayList',
  'LinkedHashSet',
  'TreeSet',
]);
const QUALIFIER_TOKENS = 4;
const COPIES: ReadonlySet<string | undefined> = new Set([
  'HashSet',
  'ArrayList',
  'LinkedHashSet',
  'asList',
  'copyOf',
]);

function normalizedKey(source: BareSource, range: Span): Normalized | undefined {
  const { tokens } = source;
  const close = range.to - 1;
  const open = partnerAt(source, close);
  const casing =
    tokens[close]?.text === ')' && open > 1 ? NORMALIZERS.get(textAt(tokens, open - 1)) : undefined;
  return casing !== undefined && tokens[open - 2]?.text === '.'
    ? { casing, inner: { from: range.from, to: open - 2 } }
    : undefined;
}

function hasCase(text: string, casing: string): boolean {
  return text !== (casing === LOWER ? text.toLowerCase() : text.toUpperCase());
}

function unqualified(source: BareSource, { from, to }: Span): number {
  const start = textOf(source, { from, to: Math.min(from + QUALIFIER_TOKENS, to) });
  return start === 'java.util.' ? from + QUALIFIER_TOKENS : from;
}

function literalElements(source: BareSource, range: Span): (string | undefined)[] | undefined {
  const tokens = source.tokens.slice(unqualified(source, range), range.to);
  const strings = tokens.filter(({ kind }) => kind === 'string');
  const others = tokens.filter(
    ({ kind, text }) =>
      kind !== 'string' &&
      !(kind === 'identifier' && LITERAL_FACTORIES.has(text)) &&
      !'(),.<>?'.includes(text),
  );
  return strings.length > 0 && others.length === 0
    ? strings.map((token) => literalText(token))
    : undefined;
}

function soleArgument(source: BareSource, open: number): string | undefined {
  const args =
    open === -1 ? [] : splitTopLevel(source, { from: open + 1, to: partnerAt(source, open) });
  const [only] = args;
  return args.length === 1 && only !== undefined && only.to - only.from === 1
    ? source.tokens[only.from]?.text
    : undefined;
}

function copiedParameter(source: BareSource, range: Span, frame: Frame | undefined): boolean {
  const { tokens } = source;
  const open = tokens.findIndex(
    (token, index) => index >= range.from && index < range.to && token.text === '(',
  );
  const callee = tokens.slice(range.from, open).filter(({ kind }) => kind === 'identifier');
  const argument = soleArgument(source, open);
  return (
    COPIES.has(callee.at(-1)?.text) && frame?.params.some(({ name }) => name === argument) === true
  );
}

function isThisQualified({ tokens }: SourceFile, from: number): boolean {
  return tokens[from]?.text === 'this' && tokens[from + 1]?.text === '.';
}

function receiverInitializer(source: SourceFile, { from, to }: Span): Span | undefined {
  const own = isThisQualified(source, from);
  const at = own ? from + 2 : from;
  if (to - at !== 1) {
    return undefined;
  }
  const range = initializerOf(source, textAt(source.tokens, at));
  const local = own && range !== undefined && frameAt(source, range.from) !== undefined;
  return local ? undefined : range;
}

function lookupOriginal(
  source: SourceFile,
  { call, receiver, normalized }: { call: TokenCall; receiver: Span; normalized: Normalized },
): boolean {
  const range = receiverInitializer(source, receiver);
  if (range === undefined) {
    return false;
  }
  const elements = literalElements(source, range);
  if (elements !== undefined) {
    return elements.some((value) => value !== undefined && hasCase(value, normalized.casing));
  }
  return copiedParameter(source, range, frameAt(source, call.index));
}

function fillsReceiver(source: SourceFile, scope: Scope, other: TokenCall): boolean {
  const { frame, receiverText } = scope;
  const { receiver } = other;
  return (
    receiver !== undefined &&
    FILLS.has(other.name) &&
    textOf(source, receiver) === receiverText &&
    (receiverText.startsWith('this.') || frameAt(source, other.index) === frame)
  );
}

function fillMatches(source: SourceFile, scope: Scope, other: TokenCall): Normalized | undefined {
  if (!fillsReceiver(source, scope, other)) {
    return undefined;
  }
  const fill = normalizedKey(source, other.args[0] ?? { from: 0, to: 0 });
  return fill !== undefined && textOf(source, fill.inner) === textOf(source, scope.key)
    ? fill
    : undefined;
}

function filledCasing(
  source: SourceFile,
  {
    calls,
    call,
    receiver,
    key,
  }: { calls: TokenCall[]; call: TokenCall; receiver: Span; key: Span },
): string | undefined {
  const scope = {
    frame: frameAt(source, call.index),
    receiverText: textOf(source, receiver),
    key,
  };
  for (const other of calls) {
    const fill = fillMatches(source, scope, other);
    if (fill !== undefined) {
      return fill.casing;
    }
  }
  return undefined;
}

export function findCaseLookups(source: SourceFile): MinedItem[] {
  const calls = methodCalls(source);
  return calls.flatMap((call) => {
    const [key] = call.args;
    const { receiver } = call;
    if (
      !LOOKUPS.has(call.name) ||
      receiver === undefined ||
      key === undefined ||
      call.args.length !== 1
    ) {
      return [];
    }
    const normalized = normalizedKey(source, key);
    const collection = shortText(textOf(source, receiver));
    if (normalized !== undefined) {
      return lookupOriginal(source, { call, receiver, normalized })
        ? [
            {
              line: call.line,
              kind: 'original',
              casing: normalized.casing,
              collection,
              symbol: call.name,
              key: `${collection}:${call.name}`,
            },
          ]
        : [];
    }
    const plain = key.to - key.from === 1 && source.tokens[key.from]?.kind === 'identifier';
    const casing = plain ? filledCasing(source, { calls, call, receiver, key }) : undefined;
    return casing === undefined
      ? []
      : [
          {
            line: call.line,
            kind: 'raw',
            casing,
            collection,
            symbol: call.name,
            key: `${collection}:${call.name}`,
            name: textAt(source.tokens, key.from),
          },
        ];
  });
}

function messageFor(
  { kind, casing = '', collection = '', name = '' }: Partial<MinedItem>,
  kotlin: boolean,
): string {
  const form = kotlin ? 'value.lowercase()' : 'value.toLowerCase(Locale.ROOT)';
  if (kind === 'original') {
    return (
      `The key is ${casing}-cased but \`${collection}\` holds values ` +
      `in their original case, so any value that is not ` +
      `already ${casing}-case never matches. Normalize both sides where the collection is built (\`${form}\`), ` +
      'use a case-insensitive collection, or compare with `equalsIgnoreCase`.'
    );
  }
  return (
    `\`${collection}\` is filled with the ${casing}-cased \`${name}\` but looked up with \`${name}\` as written, ` +
    'so a value with other capitals misses. Normalize the key on both sides.'
  );
}

export const caseLookupRule: MinedRule = {
  id: CASE_LOOKUP_RULE,
  find: findCaseLookups,
  message: (item, kotlin) => messageFor(item, kotlin),
};

export const CASE_LOOKUP_ALLOWED = messageFor(
  { kind: 'original', casing: LOWER, collection: '<names>' },
  false,
);
