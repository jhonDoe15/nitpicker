import { present } from '../../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import { closingIndex, scanKotlinSource } from '../../../scan/kotlin-source.mts';
import type { Argument, LambdaParts, Section, Selector, Source } from '../typed/spring-shapes.mts';

const OPENING = new Map([
  ['(', ')'],
  ['[', ']'],
  ['{', '}'],
]);
const MARK = /[()[\]{}.,]/gu;
const ANGLE = /[<>]/gu;
const LEADING_SPACES = /^ */u;
const IDENTIFIER = /^[\p{L}_][\p{L}\p{N}_]*/u;
const NAMED_ARGUMENT = /^[\p{L}_][\p{L}\p{N}_]*\s*=(?!=)\s*/u;
const DECIMAL_POINT = /^\d\.\d$/u;
const CLOSING = new Set(OPENING.values());

function sourceOf(text: string): Source {
  return { text, code: scanKotlinSource(text).code };
}

function topLevelMarks(text: string, wanted: string): number[] | undefined {
  const stack = [];
  const marks = [];
  for (const { index, 0: mark } of sourceOf(text).code.matchAll(MARK)) {
    if (OPENING.has(mark)) {
      stack.push(OPENING.get(mark));
    } else if (mark === wanted) {
      marks.push(...(stack.length === 0 ? [index] : []));
    } else if (CLOSING.has(mark) && stack.pop() !== mark) {
      return undefined;
    }
  }
  return stack.length === 0 ? marks : undefined;
}

function memberDot(text: string, index: number): boolean {
  return (
    text[index] === '.' &&
    text[index - 1] !== '.' &&
    text[index + 1] !== '.' &&
    !DECIMAL_POINT.test(text.slice(Math.max(index - 1, 0), index + 2))
  );
}

export function lastSelector(text: string): { head: string; selector: string } | undefined {
  const split = topLevelMarks(text, '.')
    ?.filter((index) => memberDot(text, index))
    .at(-1);
  if (split === undefined || split <= 0) {
    return undefined;
  }
  return {
    head: text.slice(0, split).replace(/\?$/u, '').trim(),
    selector: text.slice(split + 1).trim(),
  };
}

export function splitArguments(text: string): Argument[] {
  const bounds = [-1, ...(topLevelMarks(text, ',') ?? []), text.length];
  return bounds
    .slice(1)
    .map((end, index) => text.slice(present(bounds[index]) + 1, end).trim())
    .filter((part) => part !== '')
    .map((part) => {
      const value = part.replace(NAMED_ARGUMENT, '');
      return { text: value.replace(/^\*\s*/u, ''), spread: value.startsWith('*'), lambda: false };
    });
}

function closingAngle(code: string, from: number): number {
  let depth = 0;
  for (const { index, 0: mark } of code.slice(from).matchAll(ANGLE)) {
    depth += mark === '<' ? 1 : -1;
    if (depth === 0) {
      return from + index;
    }
  }
  return code.length;
}

function section(source: Source, start: number, open: string): Section | undefined {
  const from = start + present(LEADING_SPACES.exec(source.text.slice(start)))[0].length;
  if (source.text[from] !== open) {
    return { end: start };
  }
  const end = open === '<' ? closingAngle(source.code, from) : closingIndex(source.code, from);
  return end >= source.text.length
    ? undefined
    : { inner: source.text.slice(from + 1, end), end: end + 1 };
}

export function parseSelector(text: string): Selector | undefined {
  const name = IDENTIFIER.exec(text)?.[0];
  if (name === undefined) {
    return undefined;
  }
  const source = sourceOf(text);
  const types = section(source, name.length, '<');
  const values = types && section(source, types.end, '(');
  const lambda = values && section(source, values.end, '{');
  if (
    lambda === undefined ||
    values === undefined ||
    types === undefined ||
    text.slice(lambda.end).trim() !== ''
  ) {
    return undefined;
  }
  const call = values.inner !== undefined || lambda.inner !== undefined;
  return {
    name,
    call,
    typeArguments: types.inner === undefined ? undefined : `<${types.inner}>`,
    arguments: [
      ...splitArguments(values.inner ?? ''),
      ...(lambda.inner === undefined
        ? []
        : [{ text: `{${lambda.inner}}`, spread: false, lambda: true }]),
    ],
  };
}

export function normalized(text: string | undefined): string {
  return (text ?? '').replaceAll('!!', '').replaceAll('?.', '.').trim();
}

export function unwrapped(text: string): string | undefined {
  const trimmed = text.trim();
  if (!trimmed.startsWith('(') || closingIndex(sourceOf(trimmed).code, 0) !== trimmed.length - 1) {
    return undefined;
  }
  return trimmed.slice(1, -1);
}

function topLevelSplits(code: string, pattern: RegExp): { index: number; length: number }[] {
  const stack = [];
  const splits = [];
  for (const { index, 0: mark } of code.matchAll(pattern)) {
    if (OPENING.has(mark)) {
      stack.push(mark);
    } else if (CLOSING.has(mark)) {
      stack.pop();
    } else if (stack.length === 0) {
      splits.push({ index, length: mark.length });
    }
  }
  return splits;
}

export function lambdaParts(text: string | undefined): LambdaParts | undefined {
  const trimmed = (text ?? '').trim();
  if (!(trimmed.startsWith('{') && trimmed.endsWith('}'))) {
    return undefined;
  }
  const inner = sourceOf(trimmed.slice(1, -1));
  const arrow = topLevelSplits(inner.code, /->|[()[\]{}]/gu)[0];
  const head = arrow === undefined ? undefined : inner.text.slice(0, arrow.index);
  const params =
    head === undefined
      ? ['it']
      : splitArguments(head).map((parameter) => parameter.text.split(':', 1).join('').trim());
  const from = arrow === undefined ? 0 : arrow.index + arrow.length;
  const code = inner.code.slice(from);
  const last = topLevelSplits(code, /[;\n]|[()[\]{}]/gu).at(-1);
  const body = inner.text.slice(from + (last === undefined ? 0 : last.index + 1)).trim();
  return body === '' ? undefined : { params, body };
}
