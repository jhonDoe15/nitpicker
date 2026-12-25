import { lineAt } from '../../../../../shared/conventions/lines.mts';
import { firstGroups } from '../../../../../shared/lists/match-pairs.mts';
import { present } from '../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import { blankLiterals, packageOf } from '../java-sources.mts';
import { supertypesOf } from '../test-only/scanned-subtypes.mts';

export type TypeName = {
  readonly className: string;
  readonly packageName: string;
  readonly simpleName: string;
};

export type DeclaredType = {
  readonly name: string;
  readonly line: number;
  readonly isPublic: boolean;
  readonly supertypes: readonly string[];
};

export type ParsedSource = {
  readonly packageName: string;
  readonly types: readonly DeclaredType[];
  readonly signatures: ReadonlySet<string>;
  readonly imports: readonly string[];
  readonly annotated: boolean;
  readonly hasMain: boolean;
  readonly reflectable: boolean;
  readonly serialVersioned: boolean;
};

export type Block = 'top' | 'type' | 'interface' | 'body';

export type Segment = { readonly segment: string; readonly index: number };

type Scan = {
  readonly text: string;
  readonly stack: Block[];
  readonly types: DeclaredType[];
  readonly signatures: Set<string>;
};

const INTERFACE = 'interface';
const BOUNDARY = /[{};]/gu;
const ARGUMENTS = /@[\w$.]+\s*\([^()]*\)/gu;
const SPACES = /\s+/gu;
const ASSIGNED = /=.*/su;
export const TYPE_HEADER = /(?<![\w$.])(class|@?interface|enum|record)\s+([A-Za-z_$][\w$]*)/u;
export const PRIVATE = /(?<![\w$])private(?![\w$])/u;
const PUBLIC = /(?<![\w$])public(?![\w$])/u;
const EXPOSING = /(?<![\w$])(?:public|protected)(?![\w$])/u;
const IMPORT = /^\s*import\s+(?:static\s+)?([\w$.]+)/gmu;
const MARKERS = 'Override|Deprecated|SuppressWarnings|FunctionalInterface|SafeVarargs';
const ANNOTATION = new RegExp(String.raw`@(?!(?:${MARKERS}|Nullable|NonNull)\b)\s*[A-Za-z_$]`, 'u');
const ACCESSOR = String.raw`(?:get|is)[A-Z]\w* ?\( ?\)`;
const RESULT = String.raw`(?:final )?(?!static\b)[\w$.<>,?\[\] ]+?`;
const BEAN = new RegExp(String.raw`(?<![\w$])public ${RESULT} ${ACCESSOR}`, 'u');
const PUBLIC_FIELD =
  /(?<![\w$])public (?!(?:static|abstract|class|interface|enum|record)\b)[^(){};=]+[;=]/u;
const RECORD = /(?<![\w$.])record [A-Za-z_$][\w$]* ?[<(]/u;
const MAIN = /(?<![\w$.])void\s+main\s*\(/u;
const WORD = /[A-Za-z_$][\w$]*/gu;

export function wordsIn(text: string): string[] {
  return text.match(WORD) ?? [];
}

export function segmentsOf(text: string): Segment[] {
  let start = 0;
  return [...text.matchAll(BOUNDARY)].map((match) => {
    const index = start;
    start = match.index + 1;
    return { segment: text.slice(index, start), index };
  });
}

export function blockOf(header: RegExpExecArray | undefined): Block {
  if (header === undefined) {
    return 'body';
  }
  return header[1]?.endsWith(INTERFACE) === true ? INTERFACE : 'type';
}

function isSignature(text: string, enclosing: Block, isType: boolean): boolean {
  if (enclosing === 'body' || PRIVATE.test(text)) {
    return false;
  }
  return enclosing === INTERFACE || isType || EXPOSING.test(text);
}

export function declaredType(
  text: string,
  { segment, index }: Segment,
  header: RegExpExecArray,
): DeclaredType {
  return {
    name: present(header[2]),
    line: lineAt(text, index + header.index),
    isPublic: PUBLIC.test(segment.slice(0, header.index)),
    supertypes: supertypesOf(segment.slice(header.index)),
  };
}

function signatureWords(segment: string): string[] {
  return wordsIn(segment.replace(ARGUMENTS, ' ').replace(ASSIGNED, ''));
}

function recordSignature(signatures: Set<string>, segment: string): void {
  for (const word of signatureWords(segment)) {
    signatures.add(word);
  }
}

function trackBlock(stack: Block[], segment: string, header: RegExpExecArray | undefined): void {
  if (segment.endsWith('{')) {
    stack.push(stack.at(-1) === 'body' ? 'body' : blockOf(header));
  } else if (segment.endsWith('}')) {
    stack.pop();
  }
}

function scanSegment({ text, stack, types, signatures }: Scan, part: Segment): void {
  const { segment } = part;
  const enclosing = stack.at(-1) ?? 'top';
  const header = segment.endsWith('{') ? (TYPE_HEADER.exec(segment) ?? undefined) : undefined;
  if (header !== undefined && enclosing === 'top') {
    types.push(declaredType(text, part, header));
  }
  if (isSignature(segment, enclosing, header !== undefined)) {
    recordSignature(signatures, segment);
  }
  trackBlock(stack, segment, header);
}

export function parseSource(raw: string): ParsedSource {
  const text = blankLiterals(raw);
  const scan: Scan = { text, stack: ['top'], types: [], signatures: new Set<string>() };
  for (const part of segmentsOf(text)) {
    scanSegment(scan, part);
  }
  const { types, signatures } = scan;
  const spaced = text.replace(SPACES, ' ');
  return {
    packageName: packageOf(text),
    types,
    signatures,
    imports: firstGroups(text, IMPORT),
    annotated: ANNOTATION.test(text),
    hasMain: MAIN.test(text),
    serialVersioned: text.includes('serialVersionUID'),
    reflectable: BEAN.test(spaced) || PUBLIC_FIELD.test(spaced) || RECORD.test(spaced),
  };
}
