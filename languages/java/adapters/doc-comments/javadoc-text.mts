const HTML_TAG = new RegExp(
  String.raw`<\/?(?:p|br|ul|ol|li|b|i|u|em|strong|code|a|h[1-6]|table|thead|tbody|tr|td|th|div|span|` +
    String.raw`blockquote|dl|dt|dd|sup|sub|tt|hr|img|small|big|caption)\b[^>\n]{0,200}>`,
  'giu',
);
const PRE_TAG = /<(\/?)pre\b[^>\n]{0,200}>/giu;
const LIST_TAG = /<(\/?)(?:ul|ol)\b[^>\n]{0,200}>|<li\b[^>\n]{0,200}>/giu;
const LIST_BOUNDARY_TAG = /<(\/?)(?:ul|ol)\b[^>\n]{0,200}>/giu;
const CODE_SPAN = /\{@(?:code|literal)\b(?:[^{}]|\{[^{}]*\})*\}/giu;
const ENTITY = /&#?\w+;/gu;
const FENCE = '```';
const JAVADOC_MARKER = /^\s*\*+/u;
const BULLET_PREFIX = /^(?:[-*+•]|\d+[.)])\s/u;
const TAG_START = /^@[A-Za-z]/u;

type JavadocState = {
  insidePre: boolean;
  listDepth: number;
  readonly closedLists: ReadonlySet<number>;
};
type ListTag = {
  readonly text: string;
  readonly closing: string | undefined;
  readonly start: number;
};
type Segment = { readonly text: string; readonly masked: string; readonly at: number };

function prose(text: string): string {
  return text.replaceAll(HTML_TAG, ' ').replaceAll(ENTITY, ' ');
}

function formattedProse(text: string, asList: boolean): string {
  const plain = prose(text);
  const trimmed = plain.trim();
  if (!asList || trimmed === '' || BULLET_PREFIX.test(trimmed) || TAG_START.test(trimmed)) {
    return plain;
  }
  return `- ${trimmed}`;
}

function maskedCodeSpans(text: string): string {
  return text.replaceAll(CODE_SPAN, (span) =>
    span.replaceAll(/[^\n]+/gu, (line) => ' '.repeat(line.length)),
  );
}

function closeList(open: number[], closed: Set<number>): void {
  const start = open.pop();
  if (start !== undefined) {
    closed.add(start);
  }
}

function closedListStarts(masked: string): Set<number> {
  const open: number[] = [];
  const closed = new Set<number>();
  for (const { index, 1: closing } of masked.matchAll(LIST_BOUNDARY_TAG)) {
    if (closing === '/') {
      closeList(open, closed);
    } else {
      open.push(index);
    }
  }
  return closed;
}

function stepListTag(tag: ListTag, state: JavadocState): boolean {
  if (tag.closing === '/') {
    state.listDepth = Math.max(0, state.listDepth - 1);
    return false;
  }
  if (/^<li\b/iu.test(tag.text)) {
    return true;
  }
  if (state.closedLists.has(tag.start)) {
    state.listDepth += 1;
  }
  return false;
}

function within(segment: Segment, from: number, to?: number): Segment {
  return {
    text: segment.text.slice(from, to),
    masked: segment.masked.slice(from, to),
    at: segment.at + from,
  };
}

function listLines(segment: Segment, state: JavadocState): string[] {
  const lines: string[] = [];
  let start = 0;
  let inItem = false;
  for (const { index, 0: tag, 1: closing } of segment.masked.matchAll(LIST_TAG)) {
    lines.push(formattedProse(segment.text.slice(start, index), state.listDepth > 0 || inItem));
    inItem = stepListTag({ text: tag, closing, start: segment.at + index }, state);
    start = index + tag.length;
  }
  return [...lines, formattedProse(segment.text.slice(start), state.listDepth > 0 || inItem)];
}

function sectionLines(piece: Segment, state: JavadocState): string[] {
  return state.insidePre ? [piece.text] : listLines(piece, state);
}

function preLines(line: Segment, state: JavadocState): string[] {
  const sections: string[][] = [];
  let start = 0;
  for (const { index, 0: tag, 1: closing } of line.masked.matchAll(PRE_TAG)) {
    if ((closing === '/') === state.insidePre) {
      sections.push(sectionLines(within(line, start, index), state), [FENCE]);
      state.insidePre = !state.insidePre;
      start = index + tag.length;
    }
  }
  return [...sections.flat(), ...sectionLines(within(line, start), state)];
}

export function javadocText(text: string): string {
  const lines = text.split('\n').map((raw) => raw.replace(JAVADOC_MARKER, ''));
  const masked = maskedCodeSpans(lines.join('\n'));
  const state: JavadocState = {
    insidePre: false,
    listDepth: 0,
    closedLists: closedListStarts(masked),
  };
  let at = 0;
  return lines
    .flatMap((line) => {
      const segment = { text: line, masked: masked.slice(at, at + line.length), at };
      at += line.length + 1;
      return preLines(segment, state);
    })
    .join('\n');
}
