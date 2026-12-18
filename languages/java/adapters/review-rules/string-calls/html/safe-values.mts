import { textAt } from '../../../reuse/source/jvm-members.mts';
import type { BareSource } from '../../max-value-sums/sum-types.mts';
import type { Token } from '../../../reuse/jvm-reuse-types.mts';

const CONSTANT = /^[A-Z][A-Z\d_]*[A-Z\d]$/u;
const CLASS_NAME =
  /^(?:(?:[\w$]+\.)*[\w$]+\.class|(?:this\.)?getClass\(\))\.get(?:Simple|Canonical)?Name\(\)$/u;
const KOTLIN_CLASS_NAME =
  /^(?:[\w$]+\.)*[\w$]+::class(?:\.java)?\.(?:simpleName|qualifiedName|name|canonicalName)$/u;
const JAVA_ENDS = new Set([';', ',']);
const KOTLIN_ENDS = new Set([';', '}', ')']);
const NOT_TYPES = new Set(['return', 'new', 'throw', 'else', 'case', 'yield', 'instanceof', 'in']);
const BINDING_ENDS = new Set([',', ')', ';', ':', '->']);
const KOTLIN_DECLARES = new Set(['val', 'var']);
const KOTLIN_TYPE_SPAN = 3;

export function isConstantName(name: string): boolean {
  return CONSTANT.test(name);
}

export function isConstantTokens(tokens: readonly Token[]): boolean {
  const named = tokens.every((token, at) =>
    at % 2 === 0 ? token.kind === 'identifier' : token.text === '.',
  );
  return (
    named &&
    tokens.length > 1 &&
    tokens.length % 2 === 1 &&
    tokens.slice(-1).some(({ text }) => isConstantName(text))
  );
}

type SourceTokens = Pick<BareSource, 'tokens' | 'kotlin'>;

function isKotlinParameter(before: string, next: string): boolean {
  return next === ':' && (before === '(' || before === ',');
}

function isParameter({ tokens, kotlin }: SourceTokens, index: number): boolean {
  const before = textAt(tokens, index - 1);
  const next = textAt(tokens, index + 1);
  if (kotlin) {
    return isKotlinParameter(before, next);
  }
  return (
    tokens[index - 1]?.kind === 'identifier' &&
    !NOT_TYPES.has(before) &&
    [',', ')', '->'].includes(next)
  );
}

export function constantNames(source: SourceTokens): Set<string> {
  const { tokens } = source;
  const named = tokens.flatMap(({ kind, text, names }) => {
    if (kind === 'identifier') {
      return [text];
    }
    return kind === 'string' ? (names ?? []) : [];
  });
  const parameters = new Set(
    [...tokens.entries()]
      .filter(([index]) => isParameter(source, index))
      .map(([, { text }]) => text),
  );
  return new Set(named.filter((name) => isConstantName(name) && !parameters.has(name)));
}

export function isClassNameTokens(tokens: readonly Token[]): boolean {
  const text = tokens.map(({ text: part }) => part).join('');
  return CLASS_NAME.test(text) || KOTLIN_CLASS_NAME.test(text);
}

function endsKotlinValue(value: Token, next: Token | undefined): boolean {
  return next === undefined || next.line > value.line || KOTLIN_ENDS.has(next.text);
}

function isLiteralAt({ tokens, kotlin }: SourceTokens, at: number) {
  const value = tokens[at];
  if (value?.kind !== 'string' || (value.names?.length ?? 0) > 0) {
    return false;
  }
  return kotlin ? endsKotlinValue(value, tokens[at + 1]) : JAVA_ENDS.has(textAt(tokens, at + 1));
}

function kotlinValueAt(tokens: readonly Token[], index: number): number | undefined {
  if (tokens[index + 1]?.text === '=') {
    return index + 2;
  }
  const typed = tokens[index + 1]?.text === ':' && tokens[index + KOTLIN_TYPE_SPAN]?.text === '=';
  return typed ? index + KOTLIN_TYPE_SPAN + 1 : undefined;
}

function endsType(before: Token | undefined): boolean {
  return (
    (before?.kind === 'identifier' && !NOT_TYPES.has(before.text)) ||
    before?.text === '>' ||
    before?.text === ']'
  );
}

function isJavaBinding(before: Token | undefined, next: string): boolean {
  return (endsType(before) && BINDING_ENDS.has(next)) || next === '->';
}

function isBinding({ tokens, kotlin }: SourceTokens, index: number) {
  const before = tokens[index - 1];
  const next = textAt(tokens, index + 1);
  if (kotlin) {
    return KOTLIN_DECLARES.has(textAt(tokens, index - 1)) || BINDING_ENDS.has(next);
  }
  return isJavaBinding(before, next);
}

function declaredValue({ tokens, kotlin }: SourceTokens, index: number): number | undefined {
  const declared = kotlin && KOTLIN_DECLARES.has(tokens[index - 1]?.text ?? '');
  return declared ? kotlinValueAt(tokens, index) : undefined;
}

function literalOnly(source: SourceTokens, index: number): boolean {
  const { tokens } = source;
  const value = declaredValue(source, index);
  if (value !== undefined) {
    return isLiteralAt(source, value);
  }
  if (tokens[index + 1]?.text === '=') {
    return isLiteralAt(source, index + 2);
  }
  return !(isBinding(source, index) || tokens[index + 1]?.text === '+=');
}

function assignsAt(tokens: readonly Token[], index: number): boolean {
  return tokens[index + 1]?.text === '=' || tokens[index + 1]?.text === '+=';
}

function isMemberAt(tokens: readonly Token[], index: number): boolean {
  return tokens[index - 1]?.text === '.' && tokens[index - 2]?.text !== 'this';
}

function isCandidate(source: SourceTokens, index: number, token: Token): boolean {
  const assigns = assignsAt(source.tokens, index);
  return (
    token.kind === 'identifier' &&
    (assigns || !isMemberAt(source.tokens, index)) &&
    (assigns || isBinding(source, index))
  );
}

export function literalNames(source: SourceTokens): Set<string> {
  const { tokens } = source;
  const verdicts = new Map<string, boolean>();
  for (const [index, token] of tokens.entries()) {
    if (isCandidate(source, index, token)) {
      verdicts.set(token.text, (verdicts.get(token.text) ?? true) && literalOnly(source, index));
    }
  }
  return new Set([...verdicts].filter(([, literal]) => literal).map(([name]) => name));
}

function declaredType(source: SourceTokens, index: number): string | undefined {
  const { tokens, kotlin } = source;
  if (!kotlin) {
    return tokens[index - 1]?.text;
  }
  return tokens[index + 1]?.text === ':' ? tokens[index + 2]?.text : undefined;
}

export function enumValueNames({ tokens, kotlin }: SourceTokens): Set<string> {
  const enums = new Set(
    tokens.flatMap((token, index) =>
      token.text === 'enum' && tokens[index + 1]?.kind === 'identifier'
        ? [tokens[index + (kotlin ? 2 : 1)]?.text ?? '']
        : [],
    ),
  );
  const renamed = tokens.some(
    (token, index) =>
      token.text === 'toString' && ['String', 'fun'].includes(tokens[index - 1]?.text ?? ''),
  );
  const names = new Set<string>();
  const others = new Set<string>();
  for (const [index, token] of tokens.entries()) {
    if (token.kind !== 'identifier' || !isBinding({ tokens, kotlin }, index)) {
      continue;
    }
    const type = declaredType({ tokens, kotlin }, index);
    (enums.has(type ?? '') ? names : others).add(token.text);
  }
  return renamed ? new Set<string>() : new Set([...names].filter((name) => !others.has(name)));
}
