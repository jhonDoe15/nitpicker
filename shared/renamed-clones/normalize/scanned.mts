import {
  bracketPairs,
  isCloseBracket,
  isOpenBracket,
  newlines,
  scan,
  tokenAt,
} from './scanner.mts';
import type { ScannedSyntax, Token } from './scanner.mts';
import { LANGUAGES } from './languages.mts';
import type { Language } from './languages.mts';

type Range = { readonly from: number; readonly to: number; readonly replacement: string };

const LITERAL_WORDS = new Set(['False', 'None', 'True', 'false', 'null', 'true', 'nil']);
const DATA_PUNCTUATION = new Set([',', ':', '-', '+']);
const DATA_KINDS = new Set(['string', 'number', 'comment']);
const CONTINUATION = /\\[ \t]*\r?\n[ \t]*$/u;
const UNDERSCORE = '_ ';
const ZERO = '0 ';

function isAdjacent(tokens: readonly Token[], index: number, text: string): boolean {
  const previous = tokens[index - 1];
  return previous?.text === text && previous.end === tokenAt(tokens, index).start;
}

function isJoiningDot(tokens: readonly Token[], index: number): boolean {
  return (
    tokenAt(tokens, index).text === '.' &&
    tokens[index - 1]?.kind === 'identifier' &&
    tokens[index + 1]?.kind === 'identifier'
  );
}

function isJoinedName(tokens: readonly Token[], index: number): boolean {
  return (
    tokenAt(tokens, index).kind === 'identifier' &&
    (tokens[index - 1]?.text === '.' || tokens[index + 1]?.text === '.')
  );
}

function isDottedName(tokens: readonly Token[], index: number): boolean {
  return tokenAt(tokens, index).kind === 'punctuation'
    ? isJoiningDot(tokens, index)
    : isJoinedName(tokens, index);
}

function isDataToken(tokens: readonly Token[], index: number, language: Language): boolean {
  const token = tokenAt(tokens, index);
  if (isDottedName(tokens, index) || (token.text === '>' && isAdjacent(tokens, index, '-'))) {
    return true;
  }
  if (token.kind === 'punctuation') {
    return DATA_PUNCTUATION.has(token.text);
  }
  const isWord = token.kind === 'identifier';
  return (
    DATA_KINDS.has(token.kind) ||
    (isWord && (LITERAL_WORDS.has(token.text) || language.isDataWord(token)))
  );
}

function holdsOnlyData(
  tokens: readonly Token[],
  [open, close]: readonly [number, number],
  language: Language,
): boolean {
  return tokens.slice(open + 1, close).every((token, offset) => {
    const index = open + 1 + offset;
    if (isOpenBracket(token)) {
      return language.opensData(tokens, index);
    }
    return isCloseBracket(token) || isDataToken(tokens, index, language);
  });
}

function endsStatement(text: string, previous: Token, next: Token): boolean {
  const gap = text.slice(previous.end, next.start);
  return (gap.includes('\n') && !CONTINUATION.test(gap)) || previous.text === ';';
}

function statementStarts(text: string, tokens: readonly Token[]): number[] {
  const starts: number[] = [];
  let depth = 0;
  let previous: Token | undefined;
  for (const [index, token] of tokens.entries()) {
    if (token.kind === 'comment') {
      continue;
    }
    if (previous === undefined || (depth === 0 && endsStatement(text, previous, token))) {
      starts.push(index);
    }
    depth = Math.max(0, depth + Number(isOpenBracket(token)) - Number(isCloseBracket(token)));
    previous = token;
  }
  return starts;
}

function importRanges(text: string, tokens: readonly Token[], language: Language): Range[] {
  const starts = statementStarts(text, tokens);
  return starts.flatMap((from, position) => {
    const isImport =
      tokenAt(tokens, from).kind === 'identifier' &&
      language.statementWords.has(tokenAt(tokens, from).text);
    const to = (starts[position + 1] ?? tokens.length) - 1;
    return isImport ? [{ from, to, replacement: '' }] : [];
  });
}

function dataRanges({
  tokens,
  language,
  taken,
}: {
  readonly tokens: readonly Token[];
  readonly language: Language;
  readonly taken: ReadonlySet<number>;
}): Range[] {
  const pairs = bracketPairs(tokens);
  const ranges: Range[] = [];
  let resume = 0;
  for (const [index, token] of tokens.entries()) {
    const close = pairs.get(index);
    const candidate =
      index >= resume &&
      close !== undefined &&
      !taken.has(index) &&
      isOpenBracket(token) &&
      language.opensData(tokens, index);
    if (candidate && holdsOnlyData(tokens, [index, close], language)) {
      ranges.push({ from: index, to: close, replacement: '0' });
      resume = close + 1;
    }
  }
  return ranges;
}

function replacement(token: Token, language: Language): string {
  switch (token.kind) {
    case 'identifier':
      return language.keywords.has(token.text) ? token.text : UNDERSCORE;
    case 'string':
      return `"" ${newlines(token.text)}`;
    case 'number':
      return ZERO;
    case 'comment':
      return `${newlines(token.text)} `;
    default:
      return token.text;
  }
}

function render({
  text,
  tokens,
  language,
  ranges,
}: {
  readonly text: string;
  readonly tokens: readonly Token[];
  readonly language: Language;
  readonly ranges: readonly Range[];
}): string {
  const byStart = new Map(ranges.map((range) => [range.from, range]));
  let output = '';
  let cursor = 0;
  let resume = 0;
  for (const [index, token] of tokens.entries()) {
    if (index < resume) {
      continue;
    }
    const range = byStart.get(index);
    const last = range === undefined ? token : tokenAt(tokens, range.to);
    const covered = text.slice(token.start, last.end);
    output += text.slice(cursor, token.start);
    output +=
      range === undefined
        ? replacement(token, language)
        : `${range.replacement} ${newlines(covered)}`;
    cursor = last.end;
    resume = range === undefined ? index + 1 : range.to + 1;
  }
  return output + text.slice(cursor);
}

export function normalizeScanned(text: string, name: ScannedSyntax): string {
  const language = LANGUAGES[name];
  const tokens = scan(text, language.syntax);
  const imports = importRanges(text, tokens, language);
  const taken = new Set(
    imports.flatMap(({ from, to }) => tokens.slice(from, to + 1).map((_, offset) => from + offset)),
  );
  const data = dataRanges({ tokens, language, taken });
  const ranges = [...imports, ...data].sort((left, right) => left.from - right.from);
  return render({ text, tokens, language, ranges });
}
