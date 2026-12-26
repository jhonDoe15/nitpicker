import { present } from '../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';
import { textOf } from '../../../../../../shared/values/readers.mts';
import { escapeRegExp } from '../../../../../../shared/paths/glob.mts';

const MODIFIER_WORDS =
  'public|private|protected|internal|override|open|abstract|final|data|sealed|enum|inner|value|suspend|inline|operator|infix|tailrec|external|const|lateinit|actual|expect|annotation|companion';
const MODIFIER_LINE = new RegExp(
  String.raw`^\s*(?:(?:@[\w.:]+(?:\([^)]*\))?|${MODIFIER_WORDS})\s*)+$`,
);
const ANNOTATION = /@(?:[a-z]+:)?(?:\w+\.)*([A-Za-z_]\w*)/g;
const LOOKBACK = 600;
const TYPE_HEADER_WINDOW = 300;
const CLASS_KEYWORD = /\b(?:class|object|interface)\b/g;
const TYPE_HEADER = /\b(?:class|object|interface)\b[^{};]*$/;
const DATA_MAPPED_MEMBER = new Set([
  'Column',
  'Field',
  'JsonProperty',
  'SerialName',
  'RequestParam',
  'RequestBody',
  'RequestHeader',
  'PathVariable',
]);
const DATA_MAPPED_CLASS = new Set([
  'Entity',
  'Embeddable',
  'MappedSuperclass',
  'Document',
  'Serializable',
]);

function lineStart(code: string, index: number): number {
  return code.lastIndexOf('\n', index - 1) + 1;
}

function leadingText(code: string, index: number): string {
  const start = lineStart(code, index);
  const from = Math.max(0, start - LOOKBACK);
  const above = code
    .slice(from, start)
    .split('\n')
    .slice(from === 0 ? 0 : 1, -1)
    .toReversed();
  const stop = above.findIndex((line) => !MODIFIER_LINE.test(line));
  const modifiers = stop === -1 ? above : above.slice(0, stop);
  return [code.slice(start, index), ...modifiers].join(' ');
}

export function hasModifier(code: string, index: number, word: string): boolean {
  return new RegExp(String.raw`\b${escapeRegExp(word)}\b`).test(leadingText(code, index));
}

function annotationNames(text: string): string[] {
  return [...text.matchAll(ANNOTATION)].map((match) => textOf(match[1]));
}

export function isMappedText(text: string): boolean {
  return annotationNames(text).some((name) => DATA_MAPPED_MEMBER.has(name));
}

export function isMappedMember(code: string, index: number): boolean {
  return isMappedText(leadingText(code, index));
}

export function isMappedClass(code: string, index: number): boolean {
  return annotationNames(leadingText(code, index)).some((name) => DATA_MAPPED_CLASS.has(name));
}

const DEFAULTED = /\bBoolean\?\s*=\s*(?:true|false|Boolean\.(?:TRUE|FALSE))\s*(?=$|[,)\n;])/u;
const DEFAULT_VALUE = /@(?:\w+:)?(?:[\w.]+\.)?DefaultValue\s*\(\s*[^\s)]/u;
const CONSTRAINED = /@(?:(?:field|get):)?(?:[\w.]+\.)?NotNull\b(?![^@\n]+\bgroups\b)/u;
const VALIDATION = /^\s*import\s+(?:jakarta|javax)\.validation\./mu;

export function isAlwaysBound(code: string, header: number, member: string): boolean {
  const owner = annotationNames(leadingText(code, header));
  if (!owner.includes('ConfigurationProperties')) {
    return false;
  }
  const checked = owner.includes('Validated') && CONSTRAINED.test(member) && VALIDATION.test(code);
  return checked || DEFAULTED.test(member) || DEFAULT_VALUE.test(member);
}

export function memberText(code: string, index: number): string {
  const end = code.indexOf('\n', index);
  return `${leadingText(code, index)} ${code.slice(index, end < 0 ? code.length : end)}`;
}

export function enclosingOpens(code: string): Int32Array<ArrayBuffer> {
  const enclosing = new Int32Array(code.length + 1).fill(-1);
  const open: number[] = [];
  let cursor = 0;
  for (const { index, 0: brace } of code.matchAll(/[{}]/g)) {
    enclosing.fill(open.at(-1) ?? -1, cursor, index + 1);
    cursor = index + 1;
    if (brace === '{') {
      open.push(index);
    } else {
      open.pop();
    }
  }
  enclosing.fill(open.at(-1) ?? -1, cursor);
  return enclosing;
}

export function typeHeaderAt(code: string, open: number): number | undefined {
  if (open === -1) {
    return undefined;
  }
  const from = Math.max(0, open - TYPE_HEADER_WINDOW);
  const window = code.slice(from, open);
  if (!TYPE_HEADER.test(window)) {
    return undefined;
  }
  const keywords = [...window.matchAll(CLASS_KEYWORD)];
  return from + present(keywords.at(-1)).index;
}

export function isMemberLevel(code: string, enclosing: Int32Array, offset: number): boolean {
  const open = present(enclosing[offset]);
  return open === -1 || typeHeaderAt(code, open) !== undefined;
}
