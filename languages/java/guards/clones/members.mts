import { blanked, LITERAL_OR_COMMENT } from '../../ingest/source-text.mts';

export type Member = {
  readonly kind: 'header' | 'method' | 'field' | 'constant';
  readonly start: number;
  readonly end: number;
  readonly owner: number;
  readonly annotations: string;
  readonly code: string;
};

export type TypeSpan = { readonly start: number; readonly brace: number };

export type JavaOutline = {
  readonly lines: readonly string[];
  readonly members: readonly Member[];
  readonly types: readonly TypeSpan[];
};

type Scan = {
  readonly source: string;
  readonly skeleton: string;
  readonly code: string;
  readonly newlines: readonly number[];
  readonly members: Member[];
  readonly types: TypeSpan[];
};

type Span = { readonly from: number; readonly first: number };
type Stop = { readonly at: number; readonly character: string };

const ANNOTATION = /@(?!interface\b)[\w.]+(?:\s*\()?/g;
const TYPE_KEYWORD = /(?<![\w.$])(?:class|interface|enum|record)\s+[\w$]/;
const ENUM_KEYWORD = /(?<![\w.$])enum\s+[\w$]/;
const NON_BLANK = /\S/g;
const LONG_ANNOTATION_LINES = 5;

function spaces(text: string): string {
  return text.replaceAll(/[^\n]/g, ' ');
}

function withoutComments(source: string): string {
  return source.replace(LITERAL_OR_COMMENT, (match) =>
    match.startsWith('/') ? spaces(match) : match,
  );
}

function closing(text: string, open: number): number {
  const opener = text.charAt(open);
  const closer = opener === '(' ? ')' : '}';
  let depth = 0;
  for (let at = open; at < text.length; at += 1) {
    const character = text.charAt(at);
    depth += Number(character === opener) - Number(character === closer);
    if (depth === 0) {
      return at;
    }
  }
  return text.length - 1;
}

function annotationSpans(skeleton: string): [number, number][] {
  const spans: [number, number][] = [];
  let covered = 0;
  for (const match of skeleton.matchAll(ANNOTATION)) {
    const last = match.index + match[0].length - 1;
    const end = match[0].endsWith('(') ? closing(skeleton, last) + 1 : last + 1;
    if (match.index >= covered) {
      spans.push([match.index, end]);
      covered = end;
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

function lineAt({ newlines }: Scan, offset: number): number {
  let low = 0;
  let high = newlines.length;
  while (low < high) {
    const middle = Math.floor((low + high) / 2);
    if ((newlines[middle] ?? offset) < offset) {
      low = middle + 1;
    } else {
      high = middle;
    }
  }
  return low + 1;
}

function firstCode(text: string, from: number): number {
  NON_BLANK.lastIndex = from;
  return NON_BLANK.exec(text)?.index ?? text.length;
}

function nextStop(skeleton: string, from: number, stops: string): Stop {
  let depth = 0;
  for (let at = from; at < skeleton.length; at += 1) {
    const character = skeleton.charAt(at);
    depth += Number(character === '(') - Number(character === ')');
    if (depth <= 0 && stops.includes(character)) {
      return { at, character };
    }
  }
  return { at: skeleton.length, character: '' };
}

function addMember(
  scan: Scan,
  { from, first }: Span,
  { kind, end, owner }: Pick<Member, 'kind' | 'owner'> & { readonly end: number },
): void {
  const written = Math.min(first, firstCode(scan.code, from));
  scan.members.push({
    kind,
    owner,
    start: lineAt(scan, written),
    end: lineAt(scan, end),
    annotations: scan.source.slice(from, written),
    code: scan.code.slice(written, end + 1),
  });
}

function addType(scan: Scan, span: Span, brace: number): number {
  const owner = scan.types.length;
  scan.types.push({
    start: lineAt(scan, firstCode(scan.source, span.from)),
    brace: lineAt(scan, brace),
  });
  addMember(scan, span, { kind: 'header', end: brace, owner });
  const header = scan.skeleton.slice(span.first, brace);
  const body = ENUM_KEYWORD.test(header) ? readConstants(scan, brace + 1, owner) : brace + 1;
  return readBody(scan, body, owner);
}

function readConstants(scan: Scan, start: number, owner: number): number {
  let from = start;
  for (;;) {
    const first = firstCode(scan.skeleton, from);
    let stop = nextStop(scan.skeleton, first, '{,;}');
    if (stop.character === '{') {
      stop = nextStop(scan.skeleton, closing(scan.skeleton, stop.at) + 1, ',;}');
    }
    if (stop.at > first) {
      const end = stop.character === '}' ? stop.at - 1 : stop.at;
      addMember(scan, { from, first }, { kind: 'constant', end, owner });
    }
    if (stop.character !== ',') {
      return stop.character === ';' ? stop.at + 1 : stop.at;
    }
    from = stop.at + 1;
  }
}

function isDeclaredValue(header: string): boolean {
  return header.includes('=') || !header.includes('(');
}

function readPastBraces(scan: Scan, span: Span, stop: Stop): { at: number; isField: boolean } {
  let found = stop;
  let isField = false;
  while (found.character === '{') {
    const header = scan.skeleton.slice(span.first, found.at);
    const close = closing(scan.skeleton, found.at);
    if (!header.includes('=')) {
      return { at: close, isField };
    }
    isField = true;
    found = nextStop(scan.skeleton, close + 1, '{;');
  }
  return {
    at: found.at,
    isField: isField || isDeclaredValue(scan.skeleton.slice(span.first, found.at)),
  };
}

function readBody(scan: Scan, start: number, owner: number): number {
  let from = start;
  for (;;) {
    const first = firstCode(scan.skeleton, from);
    if (first >= scan.skeleton.length || scan.skeleton.charAt(first) === '}') {
      return first + 1;
    }
    const stop = nextStop(scan.skeleton, first, '{;');
    const header = scan.skeleton.slice(first, stop.at);
    if (stop.character === '{' && TYPE_KEYWORD.test(header) && !header.includes('=')) {
      from = addType(scan, { from, first }, stop.at);
      continue;
    }
    const { at, isField } = readPastBraces(scan, { from, first }, stop);
    addMember(scan, { from, first }, { kind: isField ? 'field' : 'method', end: at, owner });
    from = at + 1;
  }
}

function readTopLevel(scan: Scan): void {
  let from = 0;
  while (from < scan.skeleton.length) {
    const first = firstCode(scan.skeleton, from);
    const stop = nextStop(scan.skeleton, first, '{;');
    const isType = stop.character === '{' && TYPE_KEYWORD.test(scan.skeleton.slice(first, stop.at));
    from = isType ? addType(scan, { from, first }, stop.at) : stop.at + 1;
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
  const scan: Scan = { source, skeleton, code, newlines, members: [], types: [] };
  readTopLevel(scan);
  return { lines: code.split('\n'), members: scan.members, types: scan.types };
}
