import { isCloseBracket, isOpenBracket, SYNTAXES } from './scanner.mts';
import type { ScannedSyntax, Token } from './scanner.mts';

export type Language = {
  readonly syntax: RegExp;
  readonly keywords: ReadonlySet<string>;
  readonly statementWords: ReadonlySet<string>;
  readonly opensData: (tokens: readonly Token[], index: number) => boolean;
  readonly isDataWord: (token: Token) => boolean;
};

const PYTHON_KEYWORDS = new Set(
  (
    'False None True and as assert async await break class continue def del elif else except ' +
    'finally for from global if import in is lambda nonlocal not or pass raise return try ' +
    'while with yield'
  ).split(' '),
);
const KOTLIN_KEYWORDS = new Set(
  (
    'as break catch class continue do else false finally for fun if import in interface is ' +
    'null object package return super this throw true try typealias typeof val var when while'
  ).split(' '),
);
const JAVA_KEYWORDS = new Set(
  (
    'abstract assert boolean break byte case catch char class continue default do double else ' +
    'enum extends final finally float for if implements import instanceof int interface long ' +
    'native new package private protected public return short static super switch ' +
    'synchronized this throw throws try void volatile while var record yield'
  ).split(' '),
);
const GO_KEYWORDS = new Set(
  (
    'break case chan const continue default defer else fallthrough for func go goto if ' +
    'import interface map package range return select struct switch type var any bool byte error ' +
    'float32 float64 int int8 int16 int32 int64 rune string uint uint8 uint16 uint32 uint64 ' +
    'nil true false'
  ).split(' '),
);
const KOTLIN_DATA_CALL = /^(?:\w*Of|Pair|Triple)$/u;
const JAVA_DATA_CALL = /^(?:of|asList|ofEntries|entry)$/u;
const OPERAND_ENDS = new Set([')', ']', '}']);
const OPERAND_KINDS = new Set(['string', 'number']);
const IMPORT_PACKAGE = 'import package';

function openerOf(tokens: readonly Token[], close: number): number {
  let depth = 0;
  for (const [offset, token] of tokens
    .slice(0, close + 1)
    .reverse()
    .entries()) {
    depth += Number(isCloseBracket(token)) - Number(isOpenBracket(token));
    if (depth === 0) {
      return close - offset;
    }
  }
  return -1;
}

function opensWhenTable(tokens: readonly Token[], index: number): boolean {
  if (tokens[index]?.text !== '{' || tokens[index - 1]?.text !== ')') {
    return false;
  }
  return tokens[openerOf(tokens, index - 1) - 1]?.text === 'when';
}

function previousText(tokens: readonly Token[], index: number): string {
  return tokens[index - 1]?.text ?? '';
}

function isOperand(token: Token | undefined, keywords: ReadonlySet<string>): boolean {
  if (token === undefined) {
    return false;
  }
  const isName = token.kind === 'identifier' && !keywords.has(token.text);
  return isName || OPERAND_KINDS.has(token.kind) || OPERAND_ENDS.has(token.text);
}

export const LANGUAGES: Readonly<Record<ScannedSyntax, Language>> = {
  python: {
    syntax: SYNTAXES.python,
    keywords: PYTHON_KEYWORDS,
    statementWords: new Set('import from __all__'.split(' ')),
    opensData: (tokens, index) =>
      tokens[index]?.text === '{' || !isOperand(tokens[index - 1], PYTHON_KEYWORDS),
    isDataWord: () => false,
  },
  kotlin: {
    syntax: SYNTAXES.kotlin,
    keywords: KOTLIN_KEYWORDS,
    statementWords: new Set(IMPORT_PACKAGE.split(' ')),
    opensData: (tokens, index) =>
      (tokens[index]?.text === '(' && KOTLIN_DATA_CALL.test(previousText(tokens, index))) ||
      opensWhenTable(tokens, index),
    isDataWord: (token) => token.text === 'to' || KOTLIN_DATA_CALL.test(token.text),
  },
  java: {
    syntax: SYNTAXES.java,
    keywords: JAVA_KEYWORDS,
    statementWords: new Set(IMPORT_PACKAGE.split(' ')),
    opensData: (tokens, index) =>
      (tokens[index]?.text === '(' && JAVA_DATA_CALL.test(previousText(tokens, index))) ||
      (tokens[index]?.text === '{' && ['=', ']'].includes(previousText(tokens, index))),
    isDataWord: (token) => JAVA_DATA_CALL.test(token.text),
  },
  go: {
    syntax: SYNTAXES.go,
    keywords: GO_KEYWORDS,
    statementWords: new Set(IMPORT_PACKAGE.split(' ')),
    opensData: (tokens, index) =>
      tokens[index]?.text === '{' &&
      (tokens[index - 1]?.text === ']' || tokens[index - 2]?.text === ']'),
    isDataWord: () => false,
  },
};
