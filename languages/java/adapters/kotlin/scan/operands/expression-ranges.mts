import { chainOf } from '../../../../../../shared/traversal.mts';
import type {
  Compound,
  ExpressionRange,
  Group,
  Item,
  Token,
  TokenState,
} from '../typed/operand-shapes.mts';
import { present } from '../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';

type SplitState = TokenState & {
  lines: boolean;
  ranges: ExpressionRange[];
  current: Item[];
  compound: Compound | undefined;
  closeAfter?: number | undefined;
};

const STATEMENT_KEYWORDS = new Set([
  'val',
  'var',
  'fun',
  'return',
  'throw',
  'if',
  'else',
  'when',
  'while',
  'for',
  'do',
  'try',
  'catch',
  'finally',
  'class',
  'interface',
  'object',
  'typealias',
  'import',
  'package',
  'break',
  'continue',
]);
const HEADED = new Set(['if', 'while', 'for', 'when', 'catch']);
const SEPARATORS = new Set([',', ';', '=', '->', ':', '@']);
const COMPOUND = new Set(['+=', '-=', '*=', '/=', '%=']);
const LINE_ENDS = new Set([
  '.',
  '?.',
  '::',
  '?:',
  '&&',
  '||',
  '==',
  '!=',
  '===',
  '!==',
  '<',
  '>',
  '<=',
  '>=',
  '+',
  '-',
  '*',
  '/',
  '%',
  '..',
  '..<',
  'as',
  'as?',
  'is',
  '!is',
  'in',
  '!in',
]);
const LABELLED = new Set(['this', 'super']);
const MEMBER_MARKS = new Set(['.', '?.', '::']);
const LINE_STARTS = new Set(['.', '?.', '?:', '&&', '||', '::']);

function groupItems(closes: Map<number, number>, { from, to }: Group): Item[] {
  if (from >= to) {
    return [];
  }
  return chainOf<Item>({ token: from, close: closes.get(from) }, (item: Item) => {
    const next = (item.close ?? item.token) + 1;
    return next < to ? { token: next, close: closes.get(next) } : undefined;
  });
}

function isSeparator(tokens: Token[], item: Item): boolean {
  if (item.close !== undefined) {
    return false;
  }
  const { text } = present(tokens[item.token]);
  return SEPARATORS.has(text) || COMPOUND.has(text) || startsStatement(tokens, item.token);
}

function startsStatement(tokens: Token[], index: number): boolean {
  const { kind, text } = present(tokens[index]);
  const before = tokens[index - 1]?.text ?? '';
  return (
    (kind === 'at' && !LABELLED.has(before)) ||
    (STATEMENT_KEYWORDS.has(text) && !MEMBER_MARKS.has(before))
  );
}

function breaksLine(state: SplitState, previous: Item | undefined, item: Item): boolean {
  const { tokens } = state;
  const current = tokens[item.token];
  if (!state.lines || current?.newline !== true || previous === undefined) {
    return false;
  }
  const before = previous.close === undefined ? present(tokens[previous.token]).text : ')';
  return !(LINE_ENDS.has(before) || LINE_STARTS.has(current.text));
}

function headGroup(tokens: Token[], items: Item[], position: number): boolean {
  const keyword = present(tokens[present(items[position]).token]).text;
  const next = items[position + 1];
  return HEADED.has(keyword) && next?.close !== undefined && tokens[next.token]?.text === '(';
}

function closeRange(state: SplitState): ExpressionRange | undefined {
  if (state.current.length === 0) {
    return undefined;
  }
  const range = { items: state.current, after: state.compound };
  state.ranges.push(range);
  state.compound = undefined;
  state.current = [];
  return range;
}

function compoundAfter(text: string, target: ExpressionRange | undefined): Compound | undefined {
  return target === undefined ? undefined : { operator: text.slice(0, 1), target };
}

function splitStep(state: SplitState, position: number, item: Item): void {
  const { tokens, items } = state;
  const separates = isSeparator(tokens, item);
  const closed =
    separates || breaksLine(state, items[position - 1], item) ? closeRange(state) : undefined;
  const { text } = present(tokens[item.token]);
  if (separates && COMPOUND.has(text)) {
    state.compound = compoundAfter(text, closed);
  }
  if (separates) {
    state.closeAfter = headGroup(tokens, items, position) ? position + 1 : undefined;
    return;
  }
  state.current.push(item);
  if (state.closeAfter === position) {
    closeRange(state);
  }
}

function splitItems(tokens: Token[], items: Item[], opener: string | undefined): ExpressionRange[] {
  const lines = opener === '{' || opener === undefined;
  const state: SplitState = { tokens, items, lines, ranges: [], current: [], compound: undefined };
  for (const [position, item] of items.entries()) {
    splitStep(state, position, item);
  }
  closeRange(state);
  return state.ranges;
}

export function expressionRanges(tokens: Token[], closes: Map<number, number>): ExpressionRange[] {
  const groups: Group[] = [
    { from: 0, to: tokens.length, opener: undefined },
    ...[...closes].map(([open, close]) => ({
      from: open + 1,
      to: close,
      opener: tokens[open]?.text,
      open,
    })),
  ];
  return groups.flatMap((group) => {
    const items = groupItems(closes, group);
    const ranges = splitItems(tokens, items, group.opener);
    const [only] = ranges;
    if (ranges.length === 1 && only?.items.length === items.length) {
      only.group = group.open;
    }
    return ranges;
  });
}
