const HTML_TAG = new RegExp(
  String.raw`<\/?(?:p|br|ul|ol|li|b|i|u|em|strong|code|a|h[1-6]|table|thead|tbody|tr|td|th|div|span|` +
    String.raw`blockquote|dl|dt|dd|sup|sub|tt|hr|img|small|big|caption)\b[^>\n]{0,200}>`,
  'giu',
);
const PRE_TAG = /<(\/?)pre\b[^>\n]{0,200}>/giu;
const LIST_TAG = /<(\/?)(?:ul|ol)\b[^>\n]{0,200}>|<li\b[^>\n]{0,200}>/giu;
const LIST_CLOSE_TAG = /<\/(?:ul|ol)\b[^>\n]{0,200}>/giu;
const ENTITY = /&#?\w+;/gu;
const FENCE = '```';
const JAVADOC_MARKER = /^\s*\*+/u;
const BULLET_PREFIX = /^(?:[-*+•]|\d+[.)])\s/u;
const TAG_START = /^@[A-Za-z]/u;

type JavadocState = { insidePre: boolean; listDepth: number; listCloses: number };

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

function stepListTag(tag: string, closing: string | undefined, state: JavadocState): boolean {
  if (closing === '/') {
    state.listDepth = Math.max(0, state.listDepth - 1);
    return false;
  }
  if (/^<li\b/iu.test(tag)) {
    return true;
  }
  if (state.listCloses > 0) {
    state.listDepth += 1;
    state.listCloses -= 1;
  }
  return false;
}

function listLines(segment: string, state: JavadocState): string[] {
  const lines: string[] = [];
  let start = 0;
  let inItem = false;
  for (const { index, 0: tag, 1: closing } of segment.matchAll(LIST_TAG)) {
    lines.push(formattedProse(segment.slice(start, index), state.listDepth > 0 || inItem));
    inItem = stepListTag(tag, closing, state);
    start = index + tag.length;
  }
  return [...lines, formattedProse(segment.slice(start), state.listDepth > 0 || inItem)];
}

function preLines(line: string, state: JavadocState): string[] {
  const lines: string[] = [];
  let start = 0;
  for (const { index, 0: tag, 1: closing } of line.matchAll(PRE_TAG)) {
    if ((closing === '/') === state.insidePre) {
      const piece = line.slice(start, index);
      lines.push(...(state.insidePre ? [piece] : listLines(piece, state)), FENCE);
      state.insidePre = !state.insidePre;
      start = index + tag.length;
    }
  }
  const rest = line.slice(start);
  return [...lines, ...(state.insidePre ? [rest] : listLines(rest, state))];
}

export function javadocText(text: string): string {
  const state: JavadocState = {
    insidePre: false,
    listDepth: 0,
    listCloses: [...text.matchAll(LIST_CLOSE_TAG)].length,
  };
  return text
    .split('\n')
    .flatMap((raw) => preLines(raw.replace(JAVADOC_MARKER, ''), state))
    .join('\n');
}
