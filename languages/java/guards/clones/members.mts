import { matchingClose } from '../../../../shared/source-text/brackets/matching-close.mts';
import { blanked, LITERAL_OR_COMMENT, spaces } from '../../ingest/source-text.mts';

export type Member = {
  readonly kind: 'header' | 'method' | 'field' | 'constant';
  readonly start: number;
  readonly end: number;
  readonly owner: number;
  readonly annotations: string;
  readonly code: string;
};

type TypeSpan = { readonly start: number; readonly brace: number };

export type JavaOutline = {
  readonly lines: readonly string[];
  readonly members: readonly Member[];
  readonly types: readonly TypeSpan[];
};

type Masks = {
  readonly source: string;
  readonly skeleton: string;
  readonly code: string;
  readonly newlines: readonly number[];
};

type Frame = { readonly owner: number; constants: boolean };

type Scan = Masks & {
  readonly members: Member[];
  readonly types: TypeSpan[];
  readonly frames: Frame[];
  from: number;
  parentheses: number;
  braces: number;
  opened: number;
};

const ANNOTATION = /@(?!interface\b)[\w.]+(?:\s*\()?/g;
const PUNCTUATION = /[(){};,]/g;
const TYPE_KEYWORD = /(?<![\w.$])(?:class|interface|enum|record)\s+[\w$]/;
const ENUM_KEYWORD = /(?<![\w.$])enum\s+[\w$]/;
const NON_BLANK = /\S/g;
const LONG_ANNOTATION_LINES = 5;

function withoutComments(source: string): string {
  return source.replace(LITERAL_OR_COMMENT, (match) =>
    match.startsWith('/') ? spaces(match) : match,
  );
}

function annotationSpans(skeleton: string): [number, number][] {
  const spans: [number, number][] = [];
  let covered = 0;
  for (const match of skeleton.matchAll(ANNOTATION)) {
    const after = match.index + match[0].length;
    const close = match[0].endsWith('(') ? matchingClose(skeleton, after - 1, '()') : after - 1;
    if (match.index >= covered && close >= 0) {
      spans.push([match.index, close + 1]);
      covered = close + 1;
    }
  }
  return spans;
}

function blankSpans(text: string, spans: readonly [number, number][]): string {
  let output = '';
  let cursor = 0;
  for (const [from, to] of spans) {
    output += text.slice(cursor, from) + spaces(text.slice(from, to));
    cursor = to;
  }
  return output + text.slice(cursor);
}

function isShortAnnotation(text: string): boolean {
  return text.split('\n').length < LONG_ANNOTATION_LINES;
}

function lineAt({ newlines }: Masks, offset: number): number {
  let low = 0;
  let span = newlines.length;
  for (const _halving of newlines.length.toString(2)) {
    const middle = low + Math.floor(span / 2);
    const isAfter = (newlines[middle] ?? offset) < offset;
    low = isAfter ? middle + 1 : low;
    span = isAfter ? span - Math.floor(span / 2) - 1 : Math.floor(span / 2);
  }
  return low + 1;
}

function firstCode(text: string, from: number): number {
  NON_BLANK.lastIndex = from;
  return NON_BLANK.exec(text)?.index ?? text.length;
}

function headerBefore(scan: Scan, at: number): string {
  return scan.skeleton.slice(firstCode(scan.skeleton, scan.from), at);
}

function addMember(scan: Scan, kind: Member['kind'], end: number): void {
  const first = firstCode(scan.skeleton, scan.from);
  const written = Math.min(first, firstCode(scan.code, scan.from));
  if (first > end) {
    return;
  }
  scan.members.push({
    kind,
    owner: scan.frames.at(-1)?.owner ?? 0,
    start: lineAt(scan, written),
    end: lineAt(scan, end),
    annotations: scan.source.slice(scan.from, written),
    code: scan.code.slice(written, end + 1),
  });
}

function openType(scan: Scan, brace: number): void {
  const owner = scan.types.length;
  scan.types.push({
    start: lineAt(scan, firstCode(scan.source, scan.from)),
    brace: lineAt(scan, brace),
  });
  scan.frames.push({ owner, constants: ENUM_KEYWORD.test(headerBefore(scan, brace)) });
  addMember(scan, 'header', brace);
  scan.from = brace + 1;
}

function openBrace(scan: Scan, at: number): void {
  const header = headerBefore(scan, at);
  const inConstants = scan.frames.at(-1)?.constants === true;
  if (!inConstants && TYPE_KEYWORD.test(header) && !header.includes('=')) {
    openType(scan, at);
  } else if (scan.frames.length === 0) {
    scan.from = at + 1;
  } else {
    scan.braces = 1;
    scan.opened = at;
  }
}

function closeBody(scan: Scan, at: number): void {
  const isValue = headerBefore(scan, scan.opened).includes('=');
  if (!isValue && scan.frames.at(-1)?.constants !== true) {
    addMember(scan, 'method', at);
    scan.from = at + 1;
  }
}

function closeType(scan: Scan, at: number): void {
  if (scan.frames.at(-1)?.constants === true) {
    addMember(scan, 'constant', at - 1);
  }
  scan.frames.pop();
  scan.from = at + 1;
}

function endStatement(scan: Scan, at: number): void {
  const frame = scan.frames.at(-1);
  if (frame?.constants === true) {
    addMember(scan, 'constant', at);
    frame.constants = false;
  } else if (frame !== undefined) {
    const header = headerBefore(scan, at);
    const isValue = header.includes('=') || !header.includes('(');
    addMember(scan, isValue ? 'field' : 'method', at);
  }
  scan.from = at + 1;
}

function readInsideBody(scan: Scan, character: string, at: number): void {
  scan.braces += Number(character === '{') - Number(character === '}');
  if (scan.braces === 0) {
    closeBody(scan, at);
  }
}

function readInType(scan: Scan, character: string, at: number): void {
  if (character === '{') {
    openBrace(scan, at);
  } else if (character === '}') {
    closeType(scan, at);
  } else if (character === ';') {
    endStatement(scan, at);
  } else if (scan.frames.at(-1)?.constants === true) {
    addMember(scan, 'constant', at);
    scan.from = at + 1;
  }
}

function readPunctuation(scan: Scan, character: string, at: number): void {
  if (character === '(' || character === ')') {
    scan.parentheses += character === '(' ? 1 : -1;
  } else if (scan.parentheses <= 0) {
    const read = scan.braces > 0 ? readInsideBody : readInType;
    read(scan, character, at);
  }
}

export function javaOutline(source: string): JavaOutline {
  const bare = blanked(source);
  const annotations = annotationSpans(bare);
  const skeleton = blankSpans(bare, annotations);
  const code = blankSpans(
    withoutComments(source),
    annotations.filter(([from, to]) => isShortAnnotation(source.slice(from, to))),
  );
  const newlines = [...source.matchAll(/\n/g)].map((match) => match.index);
  const masks = { source, skeleton, code, newlines };
  const scan: Scan = {
    ...masks,
    members: [],
    types: [],
    frames: [],
    from: 0,
    parentheses: 0,
    braces: 0,
    opened: 0,
  };
  for (const match of skeleton.matchAll(PUNCTUATION)) {
    readPunctuation(scan, match[0], match.index);
  }
  return { lines: code.split('\n'), members: scan.members, types: scan.types };
}
