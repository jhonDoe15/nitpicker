import { textOf } from '../../../../../../shared/values/readers.mts';
import {
  MUTABLE_MODULE_STATE,
  GENERIC_TYPE_NAME,
  GENERIC_FILE_NAME,
  GENERIC_PACKAGE_NAME,
} from '../../../../catalog/kotlin/rules/source-rule-names.mts';
import {
  ACCEPTED_MANAGER_ROLES,
  CONTAINER_NAME_WORDS,
  GENERIC_NAME_WORDS,
} from '../../../../../../shared/naming/smell-words.mts';
import { withoutGenerics } from '../../../review-rules/java-sources.mts';
import { braceDepths, closingIndex, parenDepths } from '../kotlin-source.mts';
import { smallest } from '../../../../../../shared/lists/lists.mts';
import type { Scanned } from '../typed/scan-shapes.mts';
import { present } from '../../../../../../shared/near-duplicates/tree-sitter/shape-nodes.mts';

type Parts = { type: string | undefined; assign?: string; value?: string };
type Property = { keyword: string; type: string | undefined; value: string | undefined };
type DeclaredType = { name: string; header: string; offset: number };
type Flagged = { rule: string; offset: number; subject: string };

const OBJECT_BODY =
  /(?<![\w.])(?:companion\s+object(?:\s+[A-Za-z_]\w*)?|object\s+[A-Za-z_]\w*)(?:\s*:[^{}=]*|\s*)\{/g;
const PROPERTY_MODIFIERS =
  'private|public|internal|protected|override|lateinit|@Volatile|@JvmStatic|@JvmField';
const PROPERTY = new RegExp(
  [
    String.raw`^[ \t]*(?:@[\w.:]+(?:\([^)\n]*\))?\s+)*(?:(?:${PROPERTY_MODIFIERS})\s+)*`,
    String.raw`(const\s+)?(val|var)\s+(?:\`[^\`]+\`|([A-Za-z_]\w*))((?:[^\w\n][^\n]*)?)$`,
  ].join(''),
  'gm',
);
const DELEGATION = /\sby\s/;
const MUTABLE_FACTORIES = [
  'mutableListOf',
  'mutableMapOf',
  'mutableSetOf',
  'arrayListOf',
  'hashMapOf',
  'hashSetOf',
  'linkedMapOf',
  'linkedSetOf',
  'sortedMapOf',
  'sortedSetOf',
  'arrayOf',
  'intArrayOf',
  'longArrayOf',
  'doubleArrayOf',
  'byteArrayOf',
  'ArrayList',
  'HashMap',
  'HashSet',
  'LinkedHashMap',
  'LinkedHashSet',
  'TreeMap',
  'TreeSet',
  'ArrayDeque',
  'LinkedList',
  'PriorityQueue',
  'ConcurrentHashMap',
  'ConcurrentLinkedQueue',
  'CopyOnWriteArrayList',
  'AtomicInteger',
  'AtomicLong',
  'AtomicBoolean',
  'AtomicReference',
  'IntArray',
  'LongArray',
  'DoubleArray',
  'ByteArray',
  'StringBuilder',
  'MutableStateFlow',
  'MutableSharedFlow',
];
const JAVA_UTIL = String.raw`(?:java\.util\.(?:concurrent\.(?:atomic\.)?)?)?`;
const MUTABLE_FACTORY = new RegExp(
  String.raw`^${JAVA_UTIL}(?:${MUTABLE_FACTORIES.join('|')})\s*(?:<[^>]*>\s*)?[({]`,
);
const MUTABLE_TYPES =
  'Mutable\\w+|Array|IntArray|LongArray|DoubleArray|ByteArray|ArrayList|HashMap|HashSet|StringBuilder|Atomic\\w+';
const MUTABLE_TYPE = new RegExp(String.raw`^\s*:\s*(?:${MUTABLE_TYPES})\b`);

function capitalized(word: string): string {
  return word.charAt(0).toUpperCase() + word.slice(1);
}

const GENERIC_WORDS = new Set(GENERIC_NAME_WORDS);
const GENERIC_SUFFIX = GENERIC_NAME_WORDS.map(capitalized).join('|');
const CONTAINER_SUFFIX = `(?:${CONTAINER_NAME_WORDS.map(capitalized).join('|')})?`;
const CONTAINER_WORDS = new Set(CONTAINER_NAME_WORDS);
const GENERIC_TYPE = new RegExp(`(?:^|[A-Za-z0-9])((?:${GENERIC_SUFFIX})${CONTAINER_SUFFIX})$`);
const FILE_STEM = /([^/]+?)(?:\.[A-Za-z][A-Za-z0-9]*)?\.kt$/;
const WORD_SPLIT = /[^A-Za-z0-9]+|(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])/;
const TRAILING_DIGITS = /\d+$/;
const MANAGER_ROLES = new Set(ACCEPTED_MANAGER_ROLES);
const MANAGER_WORDS = new Set(['manager', 'managers']);
const ACCEPTED_MANAGER = new RegExp(
  `(?:${ACCEPTED_MANAGER_ROLES.map(capitalized).join('|')})Managers?${CONTAINER_SUFFIX}$`,
);
const VERSION_WORD = /^v?$/;
const TYPE_MODIFIERS =
  'data|sealed|abstract|open|enum|annotation|inner|value|fun|private|internal|public|protected';
const TYPE_DECLARATION = new RegExp(
  [
    String.raw`(?<![\w.])(?:(?:${TYPE_MODIFIERS})\s+)*`,
    String.raw`(?:class|interface|object|typealias)\s+\`?([A-Z]\w*)\`?(?:\s*<[^>]*>)?([^{\n]*)`,
  ].join(''),
  'g',
);
const GENERIC_PACKAGE = new RegExp(`(?:^|\\.)(?:${GENERIC_NAME_WORDS.join('|')})(?:\\.|$)`);
const PACKAGE = /^\s*package\s+([\w.`]+)/m;

const DECLARATION_MESSAGES = {
  [MUTABLE_MODULE_STATE]:
    'Keep state in an instance: a class whose object the composition root creates and passes in, holding `val`s and immutable `listOf`/`mapOf`. A top-level `var` or a mutable collection in an `object` is shared by the whole program.',
  [GENERIC_TYPE_NAME]:
    'Name this type for what it does (`PriceRounder`, `OrderTotals`), not Utils, Helper, Manager, Common or Misc. Pure logic shared between features goes in the shared package under such a name.',
  [GENERIC_FILE_NAME]:
    'Name this file for what it holds (`PriceRounding.kt`), not Utils, Helper, Manager, Common or Misc. Pure logic shared between features goes in the shared package under such a name.',
  [GENERIC_PACKAGE_NAME]:
    'Name this package for what it holds, not utils, helpers, common or misc. Pure logic shared between features goes in the shared package under a name that says what it does.',
};

function objectBodies(code: string) {
  return [...code.matchAll(OBJECT_BODY)].map((match) => {
    const open = match.index + match[0].length - 1;
    return { open, close: closingIndex(code, open) };
  });
}

function declarationParts(rest: string): Parts | undefined {
  const marks = [rest.indexOf('='), rest.search(DELEGATION)].filter((index) => index !== -1);
  const at = marks.length === 0 ? rest.length : smallest(marks);
  const head = rest.slice(0, at);
  if (head.trim() !== '' && !head.trimStart().startsWith(':')) {
    return undefined;
  }
  const type = head.trim() === '' ? undefined : head;
  if (at === rest.length) {
    return { type };
  }
  return rest[at] === '='
    ? { type, assign: '=', value: rest.slice(at + 1) }
    : { type, assign: 'by' };
}

function isMutable({ keyword, type, value }: Property): boolean {
  if (keyword === 'var') {
    return true;
  }
  return (type !== undefined && MUTABLE_TYPE.test(type)) || MUTABLE_FACTORY.test(value ?? '');
}

export function mutableModuleState(scanned: Scanned): Flagged[] {
  const { code } = scanned;
  const depths = braceDepths(code);
  const parens = parenDepths(code);
  const bodies = objectBodies(code);
  return [...code.matchAll(PROPERTY)].flatMap((match) => {
    const [, constant, keyword = '', name, rest = ''] = match;
    const parts = declarationParts(rest);
    if (parts === undefined) {
      return [];
    }
    const { type, assign, value } = parts;
    const offset = match.index + match[0].search(/\S/);
    const depth = depths[offset];
    const inObject = bodies.some(
      ({ open, close }) => open < offset && offset < close && depth === present(depths[open]) + 1,
    );
    const property: Property = {
      keyword,
      type,
      value: assign === '=' ? value?.trim() : undefined,
    };
    const declared = parens[offset] === 0 && (depth === 0 || inObject);
    if (constant !== undefined || !declared || !isMutable(property)) {
      return [];
    }
    return [{ rule: MUTABLE_MODULE_STATE, offset, subject: name ?? match[0].trim() }];
  });
}

function supertypeNames(header: string): string[] {
  const plain = withoutGenerics(header.replaceAll('->', ''));
  const colon = plain.indexOf(':');
  if (colon === -1) {
    return [];
  }
  return plain
    .slice(colon + 1)
    .split(',')
    .map((part) => /([A-Z]\w*)\s*(?:\(|$|\s|by\b)/.exec(part.trim())?.[1])
    .filter((name): name is string => name !== undefined);
}

function nameWords(name: string): string[] {
  return name
    .split(WORD_SPLIT)
    .map((word) => word.replace(TRAILING_DIGITS, '').toLowerCase())
    .filter((word) => word !== '' && !VERSION_WORD.test(word));
}

function isGenericFile(stem: string): boolean {
  const named = nameWords(stem);
  const words =
    named.length > 1 && CONTAINER_WORDS.has(present(named.at(-1))) ? named.slice(0, -1) : named;
  const last = words.at(-1) ?? '';
  const managerRole =
    MANAGER_WORDS.has(last) && MANAGER_ROLES.has(present(words.at(words.length - 2)));
  return GENERIC_WORDS.has(last) && !managerRole;
}

function fileFindings(file: string | undefined, declaredNames: string[]): Flagged[] {
  const stem = FILE_STEM.exec(file ?? '')?.[1];
  const declared = declaredNames.some((name) => name.toLowerCase() === stem?.toLowerCase());
  return stem === undefined || declared || !isGenericFile(stem)
    ? []
    : [{ rule: GENERIC_FILE_NAME, offset: 0, subject: stem }];
}

function declaredTypes(code: string): DeclaredType[] {
  return [...code.matchAll(TYPE_DECLARATION)].map((match) => ({
    name: textOf(match[1]),
    header: textOf(match[2]),
    offset: match.index,
  }));
}

function isGenericType({ name, header }: DeclaredType): boolean {
  const suffix = GENERIC_TYPE.exec(name.replace(/\d+$/, ''))?.[1];
  return (
    suffix !== undefined &&
    !ACCEPTED_MANAGER.test(name) &&
    !supertypeNames(header).some((supertype) => supertype.endsWith(suffix))
  );
}

function packageFindings(code: string): Flagged[] {
  const declared = PACKAGE.exec(code);
  const packageName = declared?.[1]?.replaceAll('`', '');
  return declared !== null && packageName !== undefined && GENERIC_PACKAGE.test(packageName)
    ? [{ rule: GENERIC_PACKAGE_NAME, offset: declared.index, subject: packageName }]
    : [];
}

export function genericNames(scanned: Scanned, context: { file?: string } = {}): Flagged[] {
  const types = declaredTypes(scanned.code);
  const typeFindings = types
    .filter(isGenericType)
    .map(({ name, offset }) => ({ rule: GENERIC_TYPE_NAME, offset, subject: name }));
  const names = types.map(({ name }) => name);
  return [...fileFindings(context.file, names), ...packageFindings(scanned.code), ...typeFindings];
}

export const kotlinSourceRules = {
  messages: DECLARATION_MESSAGES,
  main: [mutableModuleState, genericNames],
};
