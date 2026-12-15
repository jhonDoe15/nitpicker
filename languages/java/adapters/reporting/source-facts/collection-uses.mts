import {
  PARENTHESES as PARENTHESES_UNTYPED,
  balancedEnd as balancedEndUntyped,
} from '../../../../../shared/source-text/brackets/balanced.mts';

const PARENTHESES: readonly string[] = PARENTHESES_UNTYPED;
const balancedEnd: (text: string, open: number, brackets: readonly string[]) => number =
  balancedEndUntyped;

/**
 * Which static collections stay unchanged after startup, on a closed list of shapes; anything
 * outside it keeps the report. The collection must be built by a plain JDK constructor, and
 * outside startup code each use must be a call that returns a primitive or a string, or one that
 * returns or hands out elements when every element and value type is immutable. A use that
 * passes, returns or assigns the collection may change it later on a request thread. Startup
 * code may call any method except a view, which could escape.
 */
const COLLECTIONS = new Set([
  'ArrayDeque',
  'ArrayList',
  'EnumMap',
  'HashMap',
  'HashSet',
  'LinkedHashMap',
  'LinkedHashSet',
  'LinkedList',
  'TreeMap',
  'TreeSet',
]);
const IMMUTABLE = new Set([
  'Boolean',
  'Byte',
  'Character',
  'Double',
  'Float',
  'Integer',
  'Long',
  'Short',
  'String',
]);
/** Calls that return a primitive or a string, so nothing of the collection escapes. */
const SCALARS = new Set([
  'contains',
  'containsAll',
  'containsKey',
  'containsValue',
  'equals',
  'hashCode',
  'indexOf',
  'isEmpty',
  'lastIndexOf',
  'size',
  'toString',
]);
/** Calls that return or hand out elements, safe only when the elements cannot change. */
const ELEMENTS = new Set([
  'ceiling',
  'ceilingKey',
  'element',
  'first',
  'firstKey',
  'floor',
  'floorKey',
  'forEach',
  'get',
  'getFirst',
  'getLast',
  'getOrDefault',
  'higher',
  'higherKey',
  'last',
  'lastKey',
  'lower',
  'lowerKey',
  'parallelStream',
  'peek',
  'peekFirst',
  'peekLast',
  'stream',
  'toArray',
]);
const VIEWS = new Set([
  'descendingIterator',
  'descendingKeySet',
  'descendingMap',
  'descendingSet',
  'entrySet',
  'headMap',
  'headSet',
  'iterator',
  'keySet',
  'listIterator',
  'navigableKeySet',
  'reversed',
  'sequencedEntrySet',
  'sequencedKeySet',
  'sequencedValues',
  'spliterator',
  'subList',
  'subMap',
  'subSet',
  'tailMap',
  'tailSet',
  'values',
]);
const METHOD_CALL = /^\s*\.\s*([A-Za-z_$][\w$]*)\s*\(/u;
const CONSTRUCTOR = /^=\s*new\s+(?:java\s*\.\s*util\s*\.\s*)?([\w$]+)\s*(?:<[^()]*>)?\s*\(/u;
const FOR_EACH = /\bfor\s*\([^;()]*:\s*$/u;

/** How many arguments the call whose parenthesis opens at an offset passes. */
function argumentCount(text: string, open: number, close: number): number {
  let depth = 0;
  let count = text.slice(open + 1, close).trim() === '' ? 0 : 1;
  for (let at = open + 1; at < close; at += 1) {
    const character = text.charAt(at);
    depth += '([{<'.includes(character) ? 1 : ')]}>'.includes(character) ? -1 : 0;
    count += depth === 0 && character === ',' ? 1 : 0;
  }
  return count;
}

/**
 * Whether a field initializer, from its `=`, is only a JDK collection constructor with no
 * argument or one (a capacity or a collection to copy): no helper, factory or subclass, whose
 * collection may be shared or change on reads.
 */
export function isPlainCollection(initializer: string): boolean {
  const found = CONSTRUCTOR.exec(initializer);
  if (found === null || !COLLECTIONS.has(String(found[1]))) {
    return false;
  }
  const open = found[0].length - 1;
  const close = balancedEnd(initializer, open, PARENTHESES);
  return (
    argumentCount(initializer, open, close) <= 1 && /^\s*;?\s*$/u.test(initializer.slice(close + 1))
  );
}

/** The names of the enums a file declares. */
export function enumsOf(clean: string): Set<string> {
  return new Set([...clean.matchAll(/\benum\s+([\w$]+)/gu)].map(([, name]) => String(name)));
}

/**
 * Whether every type argument of a declared collection type is immutable: a String, a boxed
 * primitive or one of the given enums. A raw type, a wildcard or any other type is not.
 */
export function holdsImmutables(declared: string, enums: ReadonlySet<string>): boolean {
  const open = declared.indexOf('<');
  if (open === -1) {
    return false;
  }
  return declared
    .slice(open + 1, declared.lastIndexOf('>'))
    .split(',')
    .map((argument) => argument.trim().replace(/^java\s*\.\s*lang\s*\.\s*/u, ''))
    .every((argument) => IMMUTABLE.has(argument) || enums.has(argument));
}

/**
 * Whether the use of a collection named at an offset, with a name of a length, is allowed, in
 * startup code or not, for a collection whose elements are immutable or not.
 */
export function collectionUseAllowed(
  clean: string,
  use: number,
  length: number,
  { atStartup, immutables }: { readonly atStartup: boolean; readonly immutables: boolean },
): boolean {
  const end = use + length;
  if (FOR_EACH.test(clean.slice(Math.max(0, use - 200), use)) && /^\s*\)/u.test(clean.slice(end))) {
    return immutables;
  }
  const method = METHOD_CALL.exec(clean.slice(end, end + 200))?.[1];
  if (method === undefined) {
    return false;
  }
  if (atStartup) {
    return !VIEWS.has(method);
  }
  return SCALARS.has(method) || (immutables && ELEMENTS.has(method));
}
