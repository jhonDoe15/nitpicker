import { largest, smallest } from '../../../lists/lists.mts';
import type { LengthRange } from '../fact-types.mts';
import { required } from '../../../logic/typed/term-parts.mts';

type Range = readonly [number, number];
type Frame = {
  readonly branches: [number, number][];
  pending: Range | undefined;
  readonly lookaround: boolean;
  unknown: boolean;
};

const NONE: Range = [0, 0];
const ONE: Range = [1, 1];
const UNBOUNDED = Number.POSITIVE_INFINITY;
const SYMBOLS: Readonly<Record<string, Range>> = {
  '*': [0, UNBOUNDED],
  '+': [1, UNBOUNDED],
  '?': [0, 1],
};
const BRACES = /^\{(\d+)(,(\d*))?\}/u;
const OPEN_SOURCE = String.raw`\((?:\?(?::|=|!|<=|<!|<\w+>|P<\w+>|[imsuxUaLd-]+:))?`;
const QUANTIFIER_SOURCE = String.raw`(?:[*+?]|\{\d+(?:,\d*)?\})[?+]?`;
const FLAGS_SOURCE = String.raw`\(\?[imsuxUaLd-]+\)`;
const ESCAPE_SOURCE = String.raw`\\(?:[pPN]\{[A-Za-z][^}]*\}|[pP][A-Za-z]|x\{[\dA-Fa-f]+\}|x[\dA-Fa-f]{2}|U[\dA-Fa-f]{8}|u[\dA-Fa-f]{4}|c[\s\S]|0(?:[0-3][0-7]{2}|[0-7]{1,2})|[\s\S])`;
const CLASS_SOURCE = String.raw`\[\^?\]?(?:\\[\s\S]|[^\]\\])*\]`;
const TOKEN_SOURCES = [
  QUANTIFIER_SOURCE,
  FLAGS_SOURCE,
  String.raw`\(\?P=\w+\)`,
  OPEN_SOURCE,
  String.raw`\)`,
  String.raw`\|`,
  CLASS_SOURCE,
  ESCAPE_SOURCE,
  String.raw`[\s\S]`,
];
const TOKEN = new RegExp(TOKEN_SOURCES.join('|'), 'gu');
const QUANTIFIER = new RegExp(`^${QUANTIFIER_SOURCE}$`, 'u');
const LOOKAROUND = /^\(\?(?:=|!|<=|<!)/u;
const BACKREFERENCE = /^(?:\\[1-9k]|\(\?P=)/u;
const PYTHON_UP_TO = new RegExp(`(${ESCAPE_SOURCE}|${CLASS_SOURCE})|\\{,(\\d*)\\}`, 'gu');
const ZERO_WIDTH = /^(?:[$^]|\\[bBAzZ]|\(\?[imsuxUaLd-]+\))$/u;
const START = /^(?:\^|\\A)/u;
const END = /(?<!\\)(?:\\\\)*(?:\$|\\[zZ])$/u;

const SPACED_FLAG = /\(\?[imsuUaLd]*x[imsuxUaLd]*[-:)]/u;

function product(left: number, right: number): number {
  return left === 0 || right === 0 ? 0 : left * right;
}

function quantifierRange(token: string): Range {
  const braces = BRACES.exec(token);
  if (braces === null) {
    return required(SYMBOLS[token.charAt(0)], 'quantifier symbol');
  }
  const min = Number(braces[1]);
  if (braces[2] === undefined) {
    return [min, min];
  }
  return [min, braces[3] === '' ? UNBOUNDED : Number(braces[3])];
}

function newFrame(lookaround = false): Frame {
  return { branches: [[0, 0]], pending: undefined, lookaround, unknown: false };
}

function flush(frame: Frame): void {
  for (const branch of frame.branches.slice(-1)) {
    branch[0] += frame.pending?.[0] ?? 0;
    branch[1] += frame.pending?.[1] ?? 0;
  }
  frame.pending = undefined;
}

function rangeOf(frame: Frame): Range {
  flush(frame);
  const mins = frame.branches.map(([min]) => min);
  const maxes = frame.branches.map(([, max]) => max);
  return [smallest(mins), largest(maxes)];
}

function attach(stack: Frame[], closed: Frame): void {
  const range = rangeOf(closed);
  for (const parent of stack.slice(-1)) {
    parent.pending = closed.lookaround ? NONE : range;
    parent.unknown ||= closed.unknown && !closed.lookaround;
  }
}

function closeAll(stack: Frame[]): void {
  for (const closed of stack.slice(1).reverse()) {
    stack.pop();
    attach(stack, closed);
  }
}

function applyQuantifier(frame: Frame, token: string): void {
  const [min, max] = quantifierRange(token);
  frame.pending = frame.pending && [product(frame.pending[0], min), product(frame.pending[1], max)];
}

function closeGroup(stack: Frame[]): void {
  if (stack.length > 1) {
    for (const closed of stack.splice(-1)) {
      attach(stack, closed);
    }
  }
}

function applyStructure(token: string, frame: Frame, stack: Frame[]): void {
  if (token === ')') {
    closeGroup(stack);
  } else if (token === '|') {
    frame.branches.push([0, 0]);
  } else if (ZERO_WIDTH.test(token)) {
    frame.pending = NONE;
  } else if (BACKREFERENCE.test(token)) {
    frame.pending = ONE;
    frame.unknown = true;
  } else if (token.startsWith('(')) {
    stack.push(newFrame(LOOKAROUND.test(token)));
  } else {
    frame.pending = ONE;
  }
}

function handleToken(token: string, stack: Frame[]): void {
  const frame = required(stack.at(-1), 'pattern frame');
  if (QUANTIFIER.test(token)) {
    applyQuantifier(frame, token);
    return;
  }
  flush(frame);
  applyStructure(token, frame, stack);
}

function depthChange(token: string): number {
  if (token === ')') {
    return -1;
  }
  const opens = token.startsWith('(') && !ZERO_WIDTH.test(token) && !BACKREFERENCE.test(token);
  return opens ? 1 : 0;
}

function topLevelBranches(tokens: readonly string[]): string[] {
  const branches: string[] = [];
  let branch = '';
  let depth = 0;
  for (const token of tokens) {
    if (depth === 0 && token === '|') {
      branches.push(branch);
      branch = '';
    } else {
      depth = Math.max(0, depth + depthChange(token));
      branch += token;
    }
  }
  return [...branches, branch];
}

function isAnchored(branch: string): boolean {
  return START.test(branch) && END.test(branch);
}

function asWritten(source: string, python: boolean): string {
  return python
    ? source.replace(
        PYTHON_UP_TO,
        (_, kept: string | undefined, max: string) => kept ?? `{0,${max}}`,
      )
    : source;
}

export function patternLength(
  source: string,
  { implicitAnchors = false, python = false } = {},
): LengthRange | undefined {
  const written = asWritten(source, python);
  const text = implicitAnchors ? `^(?:${written})$` : written;
  const tokens = text.match(TOKEN) ?? [];
  if (!topLevelBranches(tokens).every(isAnchored) || SPACED_FLAG.test(text)) {
    return undefined;
  }
  const root = newFrame();
  const stack = [root];
  for (const token of tokens) {
    handleToken(token, stack);
  }
  closeAll(stack);
  const [min, max] = rangeOf(root);
  return root.unknown ? undefined : { min, max };
}
