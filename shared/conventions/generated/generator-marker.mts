import TEXTS from '../../limits/generator-texts.json' with { type: 'json' };
import { textOf } from '../../values/readers.mts';
import { closeSync, openSync, readSync } from 'node:fs';

const MARKER_LINES = 5;
const HEADER_LINES = 200;
const HEAD_BYTES = 16 * 1024;
const GENERATOR_MARKER = new RegExp(TEXTS.markers.join('|'), 'iu');
type HeaderText = {
  readonly source: string;
  readonly anyCase: boolean;
  readonly unless?: string;
};

const HEADER_TEXTS: readonly HeaderText[] = TEXTS.headers;
const GENERATOR_HEADERS = HEADER_TEXTS.map(({ source, anyCase, unless }) => {
  const flags = anyCase ? 'iu' : 'u';
  return {
    header: new RegExp(source, flags),
    veto: unless === undefined ? undefined : new RegExp(unless, flags),
  };
});
const GENERATED = /generated/iu;
export const GENERATOR_WORDS = { words: ['generated', 'do not edit'], anyCase: true };
const GENERATOR_ANNOTATION = new RegExp(
  String.raw`^[ \t]*@(?:(?:javax|jakarta)\.annotation\.(?:processing\.)?)?Generated\s*\([\s{]*(?:value\s*=[\s{]*)?"(?:` +
    [
      String.raw`org\.mapstruct\.ap\.`,
      String.raw`dagger\.`,
      String.raw`com\.google\.auto\.`,
      String.raw`org\.immutables\.`,
      String.raw`com\.querydsl\.`,
      String.raw`by gRPC proto compiler`,
      String.raw`org\.hibernate\.jpamodelgen\.`,
      String.raw`org\.openapitools\.codegen\.`,
      String.raw`io\.swagger\.codegen`,
      String.raw`org\.jooq\.codegen\.`,
      String.raw`com\.squareup\.`,
      String.raw`io\.micronaut\.`,
      String.raw`androidx\.room\.`,
    ].join('|') +
    ')',
  'mu',
);
const LINE_COMMENT = /^(?:#|\/\/)/u;
const BLOCK_START = '/*';
const BLOCK_END = '*/';
const DOCSTRING_START = /^[rRuU]?("""|''')/u;
const COMMENT_SYNTAX = /^(?:#!?|\/{2,}!?|\/?\*+!?)\s*/u;

type Header = { header: string[]; closing: string | undefined; docstring: boolean };

export function hasGeneratorMarker(text: string): boolean {
  return GENERATOR_MARKER.test(text.split('\n', MARKER_LINES).join('\n'));
}

function content(line: string): string {
  return line.replace(COMMENT_SYNTAX, '').trim();
}

function untilClosing(state: Header, line: string): void {
  const end = line.indexOf(textOf(state.closing));
  state.header.push(content(end === -1 ? line : line.slice(0, end)));
  state.closing = end === -1 ? state.closing : undefined;
}

function opening(
  state: Header,
  line: string,
  { start, closing }: { readonly start: number; readonly closing: string | undefined },
): void {
  state.closing = closing;
  untilClosing(state, line.slice(start));
}

function headerStep(state: Header, line: string): boolean {
  if (state.closing !== undefined) {
    untilClosing(state, line);
    return true;
  }
  if (line === '' || LINE_COMMENT.test(line)) {
    state.header.push(content(line));
    return true;
  }
  if (line.startsWith(BLOCK_START)) {
    opening(state, line, { start: BLOCK_START.length, closing: BLOCK_END });
    return true;
  }
  const docstring = state.docstring ? undefined : (DOCSTRING_START.exec(line) ?? undefined);
  if (docstring !== undefined) {
    state.docstring = true;
    opening(state, line, { start: docstring[0].length, closing: docstring[1] });
    return true;
  }
  return false;
}

export function headerLines(text: string): string[] {
  const state: Header = { header: [], closing: undefined, docstring: false };
  for (const line of text.split(/\r?\n/u, HEADER_LINES)) {
    if (!headerStep(state, line.trim())) {
      break;
    }
  }
  return state.header.filter(Boolean);
}

export function hasGeneratorHeader(text: string): boolean {
  return (
    GENERATED.test(text) &&
    headerLines(text).some((line) =>
      GENERATOR_HEADERS.some(({ header, veto }) => header.test(line) && veto?.test(line) !== true),
    )
  );
}

const FOREIGN_ORIGINS = [
  /^Copyright \(C\) \d{4}(?:[-,] ?\d{4})* The Android Open Source Project$/iu,
];

export function hasForeignOriginHeader(text: string): boolean {
  return headerLines(text).some((line) => FOREIGN_ORIGINS.some((origin) => origin.test(line)));
}

export function hasGeneratorAnnotation(text: string): boolean {
  return GENERATOR_ANNOTATION.test(text);
}

export function readFileHead(absolute: string): string {
  const descriptor = openSync(absolute, 'r');
  try {
    const head = Buffer.alloc(HEAD_BYTES);
    const read = readSync(descriptor, head, 0, HEAD_BYTES, 0);
    return head.subarray(0, read).toString('utf8');
  } finally {
    closeSync(descriptor);
  }
}

export function fileHasGeneratorHeader(absolute: string): boolean {
  return hasGeneratorHeader(readFileHead(absolute));
}
