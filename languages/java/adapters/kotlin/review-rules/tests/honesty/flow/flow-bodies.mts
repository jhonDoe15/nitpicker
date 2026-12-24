import { present } from '../../../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import type { TextSource } from '../../typed/discovery-types.mts';
import type { BodyRange, IfParts, WhenParts } from '../../typed/rule-types.mts';
import { closeOf, execAt, marksFrom, repeatUntil, skipSpace } from '../../discovery/text-scan.mts';

const CONTINUATION = /\s*(?:\.|\?[.:]|&&|\|\|)/u;
const ELSE = /\s*else\b\s*/u;
const IF_HEAD = /if\s*\(/u;
const STATEMENT_MARKS = /[({[)}\];\n]|(?<![\w.`])else\b/gu;
const ARROW_MARKS = /->|[()[\]{},\n]/gu;
const TYPE_LIKE = /^(?:!?is\s+\S.*|null|[A-Z]\w*(?:\s*\.\s*\w+)*)$/u;
const MAX_ELSE_CHAIN = 50;
const MAX_WHEN_BRANCHES = 500;

function nextOf(branches: BodyRange[]): number {
  return present(branches.at(-1)).next;
}

function depthStep(mark: string): number {
  if ('([{'.includes(mark)) {
    return 1;
  }
  return ')]}'.includes(mark) ? -1 : 0;
}

function closesStatement(depth: number, char: string): boolean {
  return depth < 0 || (depth === 0 && (char === ';' || char === 'else'));
}

export function statementEnd(code: string, from: number): number {
  const state = { depth: 0 };
  for (const { index, 0: char } of marksFrom(code, STATEMENT_MARKS, from)) {
    state.depth += depthStep(char);
    if (closesStatement(state.depth, char)) {
      return index;
    }
    if (char === '\n' && state.depth <= 0 && execAt(code, CONTINUATION, index + 1) === undefined) {
      return index;
    }
  }
  return code.length;
}

export function bodyRange(text: TextSource, from: number): BodyRange {
  const { code } = text;
  const start = skipSpace(code, from);
  if (code[start] === '{') {
    const close = closeOf(text, start);
    return { start: start + 1, end: close, next: close + 1 };
  }
  const end = statementEnd(code, start);
  return { start, end, next: end };
}

export function ifBranches(text: TextSource, ifIndex: number): IfParts {
  const { code } = text;
  const first = closeOf(text, code.indexOf('(', ifIndex)) + 1;
  const state = { branches: [bodyRange(text, first)], hasElse: false };
  repeatUntil(MAX_ELSE_CHAIN, () => {
    const tail = execAt(code, ELSE, nextOf(state.branches));
    if (tail === undefined) {
      return true;
    }
    const from = nextOf(state.branches) + tail[0].length;
    const isIf = execAt(code, IF_HEAD, from) !== undefined;
    state.branches.push(bodyRange(text, isIf ? closeOf(text, code.indexOf('(', from)) + 1 : from));
    state.hasElse = !isIf;
    return !isIf;
  });
  return { branches: state.branches, hasElse: state.hasElse, end: nextOf(state.branches) };
}

function nextArrow(code: string, from: number, limit: number): number {
  const state = { depth: 0 };
  for (const { index, 0: mark } of marksFrom(code, ARROW_MARKS, from)) {
    if (index >= limit) {
      return -1;
    }
    state.depth += depthStep(mark);
    if (mark === '->' && state.depth === 0) {
      return index;
    }
  }
  return -1;
}

function conditionsExhaust(conditions: string[]): boolean {
  return conditions.every(
    (text) => text === 'else' || text.split(',').every((item) => TYPE_LIKE.test(item.trim())),
  );
}

export function whenBranches(
  text: TextSource,
  whenIndex: number,
  afterKeyword: number,
): WhenParts | undefined {
  const { code } = text;
  const subject = code[skipSpace(code, afterKeyword)] === '(';
  const subjectEnd = subject ? closeOf(text, skipSpace(code, afterKeyword)) + 1 : afterKeyword;
  const open = skipSpace(code, subjectEnd);
  if (code[open] !== '{') {
    return undefined;
  }
  const close = closeOf(text, open);
  const state: { at: number; branches: BodyRange[]; conditions: string[] } = {
    at: open + 1,
    branches: [],
    conditions: [],
  };
  repeatUntil(MAX_WHEN_BRANCHES, () => {
    const arrow = nextArrow(code, state.at, close);
    if (arrow < 0) {
      return true;
    }
    const body = bodyRange(text, arrow + 2);
    state.conditions.push(code.slice(state.at, arrow).trim());
    state.branches.push(body);
    state.at = Math.max(body.next, arrow + 2);
    return false;
  });
  const exhaustive =
    state.conditions.includes('else') || (subject && conditionsExhaust(state.conditions));
  return { branches: state.branches, exhaustive, end: close + 1, from: whenIndex };
}
