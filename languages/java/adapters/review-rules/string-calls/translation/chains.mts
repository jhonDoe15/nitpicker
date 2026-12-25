import { textAt } from '../../../reuse/source/jvm-members.mts';
import { openerAt, partnerAt } from '../../hidden-fields/own-regions.mts';
import { frameAt } from '../../max-value-sums/source/source-file.mts';
import type { SourceFile, Span } from '../../max-value-sums/sum-types.mts';
import { isOperator, methodCalls, receiverStart, singleToken, stringValue } from '../calls.mts';
import type { MethodCall } from '../calls.mts';

type TranslationKind = 'like' | 'regex';
type Link = {
  readonly call: MethodCall;
  readonly replacement: string | undefined;
  readonly start: number;
};

export type TranslationHit = {
  readonly kind: TranslationKind;
  readonly line: number;
  readonly root: string;
  readonly method: string | undefined;
};

const REPLACE_NAMES = ['replace', 'replaceAll', 'replaceFirst'];
const TO_REGEX = 'toRegex';
const ROOT_LENGTH = 40;
const REGEX_ENTRIES = new Set(['compile', 'Regex', 'matches', TO_REGEX]);
const REGEX_TOKENS = new Set([
  '.*',
  '.+',
  '.',
  '.?',
  '(.*)',
  '(.+)',
  '[^/]*',
  '[^/]+',
  '[^/]',
  '([^/]*)',
  '([^/]+)',
  String.raw`[\s\S]*`,
]);
const ESCAPING_REPLACEMENT = /^\\+[%_]$|\$\{?\d|\\\$/u;
const ESCAPE_NAME = /escape|quote/iu;

function linkOf(source: SourceFile, call: MethodCall): Link | undefined {
  const second = call.args[1];
  if (call.args.length !== 2 || second === undefined) {
    return undefined;
  }
  const replacement = stringValue(singleToken(source, second));
  return { call, replacement, start: receiverStart(source, call.dot) };
}

function chainEndingAt(endingAt: ReadonlyMap<number, Link>, call: Link): Link[] {
  const chain = [call];
  for (const current of chain) {
    const before = endingAt.get(current.call.dot - 1);
    if (before !== undefined) {
      chain.push(before);
    }
  }
  return chain.toReversed();
}

function isReceiverOfLink(links: readonly Link[], link: Link): boolean {
  return links.some(({ call }) => link.call.close === call.dot - 1);
}

function kindOf(replacements: readonly string[]): TranslationKind | undefined {
  const likes = replacements.filter((text) => text === '%' || text === '_');
  if (likes.includes('%') && likes.length >= 2) {
    return 'like';
  }
  return replacements.some((text) => REGEX_TOKENS.has(text)) ? 'regex' : undefined;
}

function isRegexCall(source: SourceFile, open: number): boolean {
  const { tokens } = source;
  return textAt(tokens, open) === '(' && REGEX_ENTRIES.has(textAt(tokens, open - 1));
}

function callsToRegex({ tokens }: SourceFile, dot: number): boolean {
  return isOperator(tokens[dot], ['.']) && textAt(tokens, dot + 1) === TO_REGEX;
}

function assignedName(source: SourceFile, start: number): string | undefined {
  const { tokens } = source;
  const name = tokens[start - 2];
  const assigned = isOperator(tokens[start - 1], ['=']) && name?.kind === 'identifier';
  return assigned ? name.text : undefined;
}

function reachesRegex(source: SourceFile, link: Link): boolean {
  const first = link.start;
  const after = partnerAt(source, link.call.open) + 1;
  if (isRegexCall(source, openerAt(source, first)) || callsToRegex(source, after)) {
    return true;
  }
  const name = assignedName(source, first);
  const frame = frameAt(source, first);
  return source.tokens.some((token, index) => {
    const inside = frame === undefined || (index >= frame.body.from && index < frame.body.to);
    return inside && index > link.call.close && token.text === name && regexUse(source, index);
  });
}

function regexUse(source: SourceFile, index: number): boolean {
  return isRegexCall(source, openerAt(source, index)) || callsToRegex(source, index + 1);
}

function isConstantRoot(source: SourceFile, { from, to }: Span): boolean {
  const parts = source.tokens.slice(from, to);
  return parts.length > 0 && parts.every(({ kind, text }) => kind === 'string' || text === '+');
}

export function findTranslations(source: SourceFile): TranslationHit[] {
  const links = methodCalls(source, REPLACE_NAMES).flatMap((call) => {
    const link = linkOf(source, call);
    return link === undefined ? [] : [link];
  });
  const endingAt = new Map(links.map((link) => [link.call.close, link]));
  return links.flatMap((top) => {
    const chain = chainEndingAt(endingAt, top);
    const [first] = chain;
    if (first === undefined || isReceiverOfLink(links, top)) {
      return [];
    }
    const root = { from: first.start, to: first.call.dot };
    const replacements = chain.map(({ replacement }) => replacement ?? '');
    const kind = kindOf(replacements);
    const text = source.tokens.slice(root.from, root.to).map((token) => token.text);
    const escaped =
      replacements.some((replacement) => ESCAPING_REPLACEMENT.test(replacement)) ||
      text.some((word) => ESCAPE_NAME.test(word));
    const reported =
      chain.length >= 2 &&
      !escaped &&
      !isConstantRoot(source, root) &&
      (kind === 'like' || reachesRegex(source, top));
    return reported && kind !== undefined
      ? [
          {
            kind,
            line: top.call.line,
            root: text.join('').slice(0, ROOT_LENGTH),
            method: frameAt(source, top.call.open)?.name,
          },
        ]
      : [];
  });
}
