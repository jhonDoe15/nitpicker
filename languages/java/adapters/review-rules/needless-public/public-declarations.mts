import { lineAt as untypedLineAt } from '../../../../../shared/conventions/lines.mts';
import {
  blankLiterals as untypedBlankLiterals,
  packageOf as untypedPackageOf,
} from '../java-sources.mts';
import { supertypesOf } from '../test-only/scanned-subtypes.mts';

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

type Block = 'top' | 'type' | 'interface' | 'body';

const lineAt: (text: string, index: number) => number = untypedLineAt;
const blankLiterals: (text: string) => string = untypedBlankLiterals;
const packageOf: (text: string) => string = untypedPackageOf;

const BOUNDARY = /[{};]/gu;
const ARGUMENTS = /@[\w$.]+\s*\([^()]*\)/gu;
const SPACES = /\s+/gu;
const TYPE_HEADER = /(?<![\w$.])(class|@?interface|enum|record)\s+([A-Za-z_$][\w$]*)/u;
const PRIVATE = /(?<![\w$])private(?![\w$])/u;
const PUBLIC = /(?<![\w$])public(?![\w$])/u;
const EXPOSING = /(?<![\w$])(?:public|protected)(?![\w$])/u;
const IMPORT = /^\s*import\s+(?:static\s+)?([\w$.]+)/gmu;
const MARKERS = 'Override|Deprecated|SuppressWarnings|FunctionalInterface|SafeVarargs';
const ANNOTATION = new RegExp(String.raw`@(?!(?:${MARKERS}|Nullable|NonNull)\b)\s*[A-Za-z_$]`, 'u');
const ACCESSOR = String.raw`(?:get|is)[A-Z]\w*\s*\(\s*\)`;
const RESULT = String.raw`(?:final\s+)?(?!static\b)[\w$.<>,?\[\] ]+?`;
const BEAN = new RegExp(String.raw`(?<![\w$])public\s+${RESULT}\s+${ACCESSOR}`, 'u');
const PUBLIC_FIELD =
  /(?<![\w$])public\s+(?!(?:static|abstract|class|interface|enum|record)\b)[^(){};=]+[;=]/u;
const RECORD = /(?<![\w$.])record\s+[A-Za-z_$][\w$]*\s*[<(]/u;
const MAIN = /(?<![\w$.])void\s+main\s*\(/u;
const WORD = /[A-Za-z_$][\w$]*/gu;

export function wordsIn(text: string): string[] {
  return text.match(WORD) ?? [];
}

function segmentsOf(text: string): { readonly segment: string; readonly index: number }[] {
  let start = 0;
  return [...text.matchAll(BOUNDARY)].map((match) => {
    const index = start;
    start = match.index + 1;
    return { segment: text.slice(index, start), index };
  });
}

function blockOf(header: RegExpExecArray | null): Block {
  if (header === null) {
    return 'body';
  }
  return header[1]?.endsWith('interface') === true ? 'interface' : 'type';
}

function isSignature(text: string, enclosing: Block, isType: boolean): boolean {
  if (enclosing === 'body' || PRIVATE.test(text)) {
    return false;
  }
  return enclosing === 'interface' || isType || EXPOSING.test(text);
}

export function parseSource(raw: string): ParsedSource {
  const text = blankLiterals(raw);
  const stack: Block[] = ['top'];
  const types: DeclaredType[] = [];
  const signatures = new Set<string>();
  for (const { segment, index } of segmentsOf(text)) {
    const enclosing = stack.at(-1) ?? 'top';
    const header = segment.endsWith('{') ? TYPE_HEADER.exec(segment) : null;
    if (header !== null && enclosing === 'top') {
      types.push({
        name: header[2] ?? '',
        line: lineAt(text, index + header.index),
        isPublic: PUBLIC.test(segment.slice(0, header.index)),
        supertypes: supertypesOf(segment.slice(header.index)),
      });
    }
    if (isSignature(segment, enclosing, header !== null)) {
      for (const word of wordsIn(segment.replace(ARGUMENTS, ' ').split('=')[0] ?? '')) {
        signatures.add(word);
      }
    }
    if (segment.endsWith('{')) {
      stack.push(enclosing === 'body' ? 'body' : blockOf(header));
    } else if (segment.endsWith('}')) {
      stack.pop();
    }
  }
  const spaced = text.replace(SPACES, ' ');
  return {
    packageName: packageOf(text),
    types,
    signatures,
    imports: [...text.matchAll(IMPORT)].map((found) => found[1] ?? ''),
    annotated: ANNOTATION.test(text),
    hasMain: MAIN.test(text),
    serialVersioned: text.includes('serialVersionUID'),
    reflectable: BEAN.test(spaced) || PUBLIC_FIELD.test(spaced) || RECORD.test(spaced),
  };
}
