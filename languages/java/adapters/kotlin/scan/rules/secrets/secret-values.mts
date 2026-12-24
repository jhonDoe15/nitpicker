import type { IndexedScan, Literal } from '../../typed/scan-shapes.mts';
import { present } from '../../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';

const COMPARE = 'compare';
const LITERAL = 'literal';
const QUOTE = 'quote';
const START = 'start';

type Frame = {
  kind: string;
  valued: boolean;
  head?: string;
  name?: string | undefined;
  branches: boolean;
  lastArgument: boolean;
};
type Value = { parts: Literal[]; needsClose: boolean; dropped: boolean; closed: boolean };
type Chain = { value: Value; after: string };
type ValueState = {
  done: boolean;
  code: string;
  byStart: Map<number, Literal>;
  frames: Frame[];
  prev: string;
  found: Value[];
  skipUntil: number;
  closed?: Frame | undefined;
  chain?: Chain | undefined;
  name?: string;
};

const ROOT_FRAME: Frame = { kind: 'root', valued: true, branches: false, lastArgument: false };

function topOf(state: ValueState): Frame {
  return present(state.frames.at(-1));
}
const TOKEN = /\?:|\?\.|->|[=!]=|[<>]=?|&&|\|\||!in\b|[A-Za-z_]\w*|[()[\]{},;\n+.="]/g;
const CONTINUED_LINE = /[ \t\r\n]*(?:\?:|\?\.|\.|\+|&&|\|\||else\b|->)/y;
const ONLY_ARGUMENT_CALLS = new Set(['orElse', 'valueOf', 'copyValueOf', 'String']);
const LAST_ARGUMENT_CALLS = new Set(['getOrDefault', 'getProperty', 'requireNonNullElse']);
const LAMBDA_CALLS = new Set(['lazy', 'getOrElse', 'getOrPut', 'orElseGet', 'run']);
const COMPARISONS = new Set(['==', '!=', '<', '>', '<=', '>=', 'in', '!in']);
const KEYWORDS = new Set(['else', 'if', 'when', 'while', 'for']);
const NOT_THE_VALUE = new Set([
  'equals',
  'equalsIgnoreCase',
  'contentEquals',
  'toRegex',
  'toPattern',
  'format',
  'startsWith',
  'endsWith',
  'contains',
  'matches',
]);
const VALUE_STARTS = new Set([START, '(', '{', '?:', 'else', '->']);
const OPEN_ENDED = new Set([START, '?:', 'else', '->', '+', '=', '.', '?.', '&&', '||', COMPARE]);
const CLOSERS = new Set([')', ']', '}']);

function kindOf(text: string): string {
  if (COMPARISONS.has(text)) {
    return COMPARE;
  }
  if (/^[A-Za-z_]/.test(text)) {
    return KEYWORDS.has(text) ? text : 'name';
  }
  return text === '"' ? QUOTE : text;
}

function followsIf(state: ValueState): boolean {
  return state.prev === ')' && state.closed?.head === 'if';
}

function opensValue(state: ValueState): boolean {
  const top = topOf(state);
  if (top.kind === 'when') {
    return top.branches && state.prev === '->';
  }
  if (top.lastArgument && state.prev === ',') {
    return true;
  }
  return top.valued && (VALUE_STARTS.has(state.prev) || followsIf(state));
}

function settleChain(state: ValueState, kind: string, text: string): void {
  const { chain } = state;
  if (chain !== undefined && !(kind === QUOTE && chain.after === '+')) {
    advanceChain(state, chain, { kind, text });
  }
}

function advanceChain(
  state: ValueState,
  chain: Chain,
  { kind, text }: { kind: string; text: string },
): void {
  const dropped = chain.after === '.' ? NOT_THE_VALUE.has(text) : kind === COMPARE;
  chain.value.dropped ||= dropped;
  chain.value.closed ||= chain.after === LITERAL && kind === ')';
  const continues = chain.after === LITERAL && (kind === '.' || kind === '+');
  state.chain = continues ? { ...chain, after: kind } : undefined;
}

function quote(state: ValueState, index: number): void {
  const literal = state.byStart.get(index);
  if (literal === undefined) {
    return;
  }
  state.skipUntil = literal.end;
  const top = topOf(state);
  if (state.chain?.after === '+' && !literal.template) {
    state.chain.value.parts.push(literal);
    state.chain.after = LITERAL;
  } else if (!literal.template && opensValue(state)) {
    const value = {
      parts: [literal],
      needsClose: top.lastArgument && state.prev === ',',
      dropped: false,
      closed: false,
    };
    state.found.push(value);
    state.chain = { value, after: LITERAL };
  }
  state.prev = LITERAL;
}

function callFrame(top: Frame, name: string): Frame {
  return {
    kind: 'call',
    name,
    valued: top.valued && ONLY_ARGUMENT_CALLS.has(name),
    branches: false,
    lastArgument: top.valued && LAST_ARGUMENT_CALLS.has(name),
  };
}

function parenFrame(state: ValueState, top: Frame, bracket: string): Frame {
  if (bracket === '[') {
    return { kind: 'index', valued: false, branches: false, lastArgument: false };
  }
  if (KEYWORDS.has(state.prev) && state.prev !== 'else') {
    return {
      kind: 'head',
      head: state.prev,
      valued: false,
      branches: false,
      lastArgument: false,
    };
  }
  if (state.prev === 'name') {
    return callFrame(top, present(state.name));
  }
  return {
    kind: 'group',
    valued: top.valued && VALUE_STARTS.has(state.prev),
    branches: false,
    lastArgument: false,
  };
}

function blockFrame(state: ValueState, top: Frame): Frame {
  const { closed, prev } = state;
  if (prev === 'when' || (prev === ')' && closed?.head === 'when')) {
    return { kind: 'when', branches: top.valued, valued: false, lastArgument: false };
  }
  return { kind: 'block', valued: blockValued(state, top), branches: false, lastArgument: false };
}

function opensLambda({ closed, prev, name }: ValueState): boolean {
  if (prev === 'name') {
    return LAMBDA_CALLS.has(present(name));
  }
  return prev === ')' && closed?.kind === 'call' && LAMBDA_CALLS.has(present(closed.name));
}

function blockValued(state: ValueState, top: Frame): boolean {
  const { prev } = state;
  if (prev === '->') {
    return top.kind === 'when' ? top.branches : top.valued;
  }
  return (opensLambda(state) || followsIf(state) || prev === 'else') && top.valued;
}

function open(state: ValueState, bracket: string): void {
  const top = topOf(state);
  state.frames.push(bracket === '{' ? blockFrame(state, top) : parenFrame(state, top, bracket));
  state.prev = bracket;
}

function close(state: ValueState): void {
  if (state.frames.length === 1) {
    state.done = true;
    return;
  }
  state.closed = state.frames.pop();
  state.prev = ')';
}

function separate(state: ValueState, mark: string, index: number): void {
  const atRoot = state.frames.length === 1;
  if (mark !== '\n') {
    state.done = atRoot;
    state.prev = mark;
    return;
  }
  CONTINUED_LINE.lastIndex = index + 1;
  const continued = OPEN_ENDED.has(state.prev) || CONTINUED_LINE.test(state.code);
  state.done = atRoot && !continued;
}

function opening(kind: string): boolean {
  return kind === '(' || kind === '[' || kind === '{';
}

function step(state: ValueState, { index, 0: text }: RegExpExecArray): void {
  const kind = kindOf(text);
  settleChain(state, kind, text);
  if (kind === QUOTE) {
    quote(state, index);
  } else if (opening(kind)) {
    open(state, kind);
  } else if (CLOSERS.has(kind)) {
    close(state);
  } else if (kind === ',' || kind === ';' || kind === '\n') {
    separate(state, kind, index);
  } else {
    state.name = text;
    state.prev = kind;
  }
}

function textOf(literal: Literal): string {
  const text = literal.text.replaceAll('\\$', '$');
  return literal.raw ? text.trim() : text;
}

export function valueLiterals(
  scanned: IndexedScan,
  from: number,
): { start: number; text: string }[] {
  const state: ValueState = {
    code: scanned.code,
    byStart: scanned.index.byStart,
    frames: [ROOT_FRAME],
    prev: START,
    found: [],
    skipUntil: 0,
    done: false,
  };
  const tokens = new RegExp(TOKEN.source, 'g');
  tokens.lastIndex = from;
  for (const match of scanned.code.matchAll(tokens)) {
    if (match.index >= state.skipUntil) {
      step(state, match);
    }
    if (state.done) {
      break;
    }
  }
  return state.found
    .filter((value) => !value.dropped && (!value.needsClose || value.closed))
    .map(({ parts }) => ({ start: present(parts[0]).start, text: parts.map(textOf).join('') }));
}
