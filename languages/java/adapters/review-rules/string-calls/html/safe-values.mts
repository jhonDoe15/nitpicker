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

function isParameter(
  { tokens, kotlin }: Pick<BareSource, 'tokens' | 'kotlin'>,
  index: number,
): boolean {
  const before = tokens[index - 1]?.text ?? '';
  const next = tokens[index + 1]?.text ?? '';
  if (kotlin) {
    return next === ':' && (before === '(' || before === ',');
  }
  return (
    tokens[index - 1]?.kind === 'identifier' &&
    !NOT_TYPES.has(before) &&
    [',', ')', '->'].includes(next)
  );
}

export function constantNames(source: Pick<BareSource, 'tokens' | 'kotlin'>): Set<string> {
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

function isLiteralAt({ tokens, kotlin }: Pick<BareSource, 'tokens' | 'kotlin'>, at: number) {
  const value = tokens[at];
  const next = tokens[at + 1];
  if (value?.kind !== 'string' || (value.names?.length ?? 0) > 0) {
    return false;
  }
  if (!kotlin) {
    return JAVA_ENDS.has(next?.text ?? '');
  }
  return next === undefined || next.line > value.line || KOTLIN_ENDS.has(next.text);
}

function kotlinValueAt(tokens: readonly Token[], index: number): number | undefined {
  if (tokens[index + 1]?.text === '=') {
    return index + 2;
  }
  const typed = tokens[index + 1]?.text === ':' && tokens[index + KOTLIN_TYPE_SPAN]?.text === '=';
  return typed ? index + KOTLIN_TYPE_SPAN + 1 : undefined;
}

function isBinding({ tokens, kotlin }: Pick<BareSource, 'tokens' | 'kotlin'>, index: number) {
  const before = tokens[index - 1];
  const next = tokens[index + 1]?.text ?? '';
  if (kotlin) {
    return KOTLIN_DECLARES.has(before?.text ?? '') || BINDING_ENDS.has(next);
  }
  const typed =
    (before?.kind === 'identifier' && !NOT_TYPES.has(before.text)) ||
    before?.text === '>' ||
    before?.text === ']';
  return (typed && BINDING_ENDS.has(next)) || next === '->';
}

function literalOnly(source: Pick<BareSource, 'tokens' | 'kotlin'>, index: number): boolean {
  const { tokens, kotlin } = source;
  const declared = kotlin && KOTLIN_DECLARES.has(tokens[index - 1]?.text ?? '');
  const value = declared ? kotlinValueAt(tokens, index) : undefined;
  if (value !== undefined) {
    return isLiteralAt(source, value);
  }
  if (tokens[index + 1]?.text === '=') {
    return isLiteralAt(source, index + 2);
  }
  return !(isBinding(source, index) || tokens[index + 1]?.text === '+=');
}

export function literalNames(source: Pick<BareSource, 'tokens' | 'kotlin'>): Set<string> {
  const { tokens } = source;
  const verdicts = new Map<string, boolean>();
  for (const [index, token] of tokens.entries()) {
    const member = tokens[index - 1]?.text === '.' && tokens[index - 2]?.text !== 'this';
    const assigns = tokens[index + 1]?.text === '=' || tokens[index + 1]?.text === '+=';
    if (token.kind !== 'identifier' || (member && !assigns)) {
      continue;
    }
    if (assigns || isBinding(source, index)) {
      verdicts.set(token.text, (verdicts.get(token.text) ?? true) && literalOnly(source, index));
    }
  }
  return new Set([...verdicts].filter(([, literal]) => literal).map(([name]) => name));
}

function declaredType(
  source: Pick<BareSource, 'tokens' | 'kotlin'>,
  index: number,
): string | undefined {
  const { tokens, kotlin } = source;
  if (!kotlin) {
    return tokens[index - 1]?.text;
  }
  return tokens[index + 1]?.text === ':' ? tokens[index + 2]?.text : undefined;
}

export function enumValueNames({
  tokens,
  kotlin,
}: Pick<BareSource, 'tokens' | 'kotlin'>): Set<string> {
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
