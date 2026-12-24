import { matchesFrom } from '../kotlin-brackets.mts';
import type { ScanState } from '../typed/scan-shapes.mts';

const CHARACTER_LITERAL = /'(?:\\(?:u[0-9a-fA-F]{4}|.)|[^'\\\n])'/y;
const BACKTICKED_NAME = /`[^`\n]*`/y;
const UNREAD_IN_NAME = /["{}]/g;
const BLOCK_COMMENT_MARK = /\/\*|\*\//g;
export function blank(state: ScanState, from: number, to: number): void {
  state.ranges.push({ from, to });
  state.contextRanges.push({ from, to });
}

function blockCommentEnd(source: string, start: number): number {
  let depth = 0;
  for (const { index, 0: mark } of matchesFrom(source, BLOCK_COMMENT_MARK, start)) {
    depth += mark === '/*' ? 1 : -1;
    if (depth === 0) {
      return index + mark.length;
    }
  }
  return source.length;
}

export function lineComment(state: ScanState, index: number): void {
  const { source } = state;
  const newline = source.indexOf('\n', index);
  const end = newline === -1 ? source.length : newline;
  state.comments.push({ start: index, end, kind: 'line', text: source.slice(index + 2, end) });
  blank(state, index, end);
  state.position = end;
}

export function blockComment(state: ScanState, index: number): void {
  const { source } = state;
  const end = blockCommentEnd(source, index);
  const kdoc = source.startsWith('/**', index) && !source.startsWith('/**/', index);
  const text = source.slice(index + 2, Math.max(index + 2, end - 2));
  state.comments.push({ start: index, end, kind: kdoc ? 'doc' : 'block', text });
  blank(state, index, end);
  state.position = end;
}

export function characterLiteral(state: ScanState, index: number): void {
  const literal = new RegExp(CHARACTER_LITERAL.source, 'y');
  literal.lastIndex = index;
  if (literal.test(state.source)) {
    blank(state, index + 1, literal.lastIndex - 1);
    state.position = literal.lastIndex;
  }
}

export function backtickedName(state: ScanState, index: number): void {
  const name = new RegExp(BACKTICKED_NAME.source, 'y');
  name.lastIndex = index;
  const found = name.exec(state.source);
  if (found === null) {
    return;
  }
  for (const mark of found[0].matchAll(UNREAD_IN_NAME)) {
    blank(state, index + mark.index, index + mark.index + 1);
  }
  state.position = name.lastIndex;
}
