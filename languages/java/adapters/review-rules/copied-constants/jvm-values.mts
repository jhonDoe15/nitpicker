import type { Literal } from './constant-types.mts';

const HEX = /^0[xX]([\da-fA-F]+)[lLuU]*$/u;
const BINARY = /^0[bB]([01]+)[lLuU]*$/u;
const DECIMAL = /^(\d+(?:\.\d*)?(?:[eE][+-]?\d+)?|\.\d+(?:[eE][+-]?\d+)?)[lLfFdDuU]*$/u;
const NUMBER_START = /^\.?\d/u;
const JAVA_OCTAL = /^0([0-7]+)[lL]?$/u;
const PREFIXED: readonly (readonly [RegExp, number])[] = [
  [HEX, 16],
  [BINARY, 2],
];
const JAVA_PREFIXED: typeof PREFIXED = [[JAVA_OCTAL, 8], ...PREFIXED];

function numberValue(text: string, kotlin: boolean): number | undefined {
  const plain = text.replaceAll('_', '');
  for (const [pattern, radix] of kotlin ? PREFIXED : JAVA_PREFIXED) {
    const digits = pattern.exec(plain)?.[1];
    if (digits !== undefined) {
      return Number.parseInt(digits, radix);
    }
  }
  const decimal = DECIMAL.exec(plain)?.[1];
  return decimal === undefined ? undefined : Number(decimal);
}

function stringLiteral(text: string, kotlin: boolean): Literal | undefined {
  const isTemplate = kotlin && text.includes('$');
  const isPlain = !text.startsWith('"""') && text.length >= 2 && !isTemplate;
  return isPlain ? { kind: 'string', value: text.slice(1, -1) } : undefined;
}

export function tokenValue(
  text: string,
  { negated, kotlin }: { negated: boolean; kotlin: boolean },
): Literal | undefined {
  if (text.startsWith('"')) {
    return negated ? undefined : stringLiteral(text, kotlin);
  }
  if (!NUMBER_START.test(text)) {
    return undefined;
  }
  const value = numberValue(text, kotlin);
  return value === undefined ? undefined : { kind: 'number', value: negated ? -value : value };
}

export function initializerValue(
  texts: readonly string[],
  { kotlin }: { kotlin: boolean },
): Literal | undefined {
  const [first = '', second = ''] = texts;
  if (texts.length === 1) {
    return tokenValue(first, { negated: false, kotlin });
  }
  return texts.length === 2 && first === '-'
    ? tokenValue(second, { negated: true, kotlin })
    : undefined;
}
