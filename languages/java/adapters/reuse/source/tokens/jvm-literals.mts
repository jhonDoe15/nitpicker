import { present } from '../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
const STRING = 'string';

type Mode = typeof STRING | 'raw' | 'code';
type Marks = Readonly<Partial<Record<Mode, RegExp>>>;
type Frame = { readonly mode: Mode; depth: number };
type StringState = {
  readonly source: string;
  readonly marks: Marks;
  readonly stack: Frame[];
  end: number;
};
type Step = { readonly mark: string; readonly index: number; readonly after: number };

const RAW_QUOTES = '"""';
const COMMENT_MARKS = /\/\*|\*\//gu;
const EXTRA_QUOTES = /"*/uy;
const MARKS: Readonly<Record<'java' | 'kotlin', Marks>> = {
  java: { [STRING]: /\\[\s\S]|"|\n/gu, raw: /\\[\s\S]|"""/gu },
  kotlin: {
    string: /\\[\s\S]|"|\n|\$\{/gu,
    raw: /"""|\$\{/gu,
    code: /"""|"|'(?:\\.|[^'\\\n])*'|\/\/[^\n]*|\/\*|[{}]/gu,
  },
};

function markFrom(pattern: RegExp, source: string, from: number): RegExpExecArray | undefined {
  const marks = new RegExp(pattern.source, pattern.flags);
  marks.lastIndex = from;
  return marks.exec(source) ?? undefined;
}

export function blockCommentEnd(source: string, index: number, kotlin: boolean): number {
  const marks = new RegExp(COMMENT_MARKS.source, COMMENT_MARKS.flags);
  marks.lastIndex = index;
  let depth = 0;
  for (const { 0: mark, index: at } of source.matchAll(marks)) {
    depth += mark === '/*' ? Number(kotlin || depth === 0) : -1;
    if (depth === 0) {
      return at + mark.length;
    }
  }
  return source.length;
}

function finish(state: StringState, end: number): number | undefined {
  state.stack.pop();
  if (state.stack.length === 0) {
    state.end = end;
    return undefined;
  }
  return end;
}

function enter(state: StringState, mode: Mode, after: number): number {
  state.stack.push({ mode, depth: 0 });
  return after;
}

function inString(state: StringState, { mark, index, after }: Step): number | undefined {
  if (mark === '"') {
    return finish(state, after);
  }
  if (mark === '\n') {
    state.end = index;
    return undefined;
  }
  return mark === '${' ? enter(state, 'code', after) : after;
}

function inRaw(state: StringState, { mark, after }: Step): number | undefined {
  if (mark === RAW_QUOTES) {
    EXTRA_QUOTES.lastIndex = after;
    return finish(state, after + present(EXTRA_QUOTES.exec(state.source))[0].length);
  }
  return mark === '${' ? enter(state, 'code', after) : after;
}

function braceInCode(state: StringState, { mark, after }: Step): number | undefined {
  const top = present(state.stack.at(-1));
  if (mark === '}' && top.depth === 0) {
    return finish(state, after);
  }
  top.depth += mark === '{' ? 1 : -1;
  return after;
}

function inCode(state: StringState, found: Step): number | undefined {
  const { mark, index, after } = found;
  if (mark === '{' || mark === '}') {
    return braceInCode(state, found);
  }
  if (mark === '"' || mark === RAW_QUOTES) {
    return enter(state, mark === '"' ? STRING : 'raw', after);
  }
  return mark === '/*' ? blockCommentEnd(state.source, index, true) : after;
}

const MODES = { string: inString, raw: inRaw, code: inCode };

function step(state: StringState, at: number): number | undefined {
  const { mode } = present(state.stack.at(-1));
  const found = markFrom(present(state.marks[mode]), state.source, at);
  if (found === undefined) {
    state.end = state.source.length;
    return undefined;
  }
  const mark = found[0];
  return MODES[mode](state, { mark, index: found.index, after: found.index + mark.length });
}

export function stringEnd(source: string, index: number, { kotlin }: { kotlin: boolean }): number {
  const raw = source.startsWith(RAW_QUOTES, index);
  const state: StringState = {
    source,
    marks: MARKS[kotlin ? 'kotlin' : 'java'],
    stack: [{ mode: raw ? 'raw' : STRING, depth: 0 }],
    end: source.length,
  };
  const positions = [index + (raw ? RAW_QUOTES.length : 1)];
  for (const at of positions) {
    const next = step(state, at);
    if (next !== undefined) {
      positions.push(next);
    }
  }
  return state.end;
}
