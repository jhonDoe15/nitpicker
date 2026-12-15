import type { OutlineType } from '../../../source/frames/java-members.mts';
import { parenthesisEnd } from './java-model.mts';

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
const CONSTRUCTOR = /^=\s*new\s+(?:java\s*\.\s*util\s*\.\s*)?([\w$]+)\s*(?:<[^()]*>\s*)?\(/u;
const FOR_EACH = /\bfor\s*\([^;()]*:\s*$/u;
const NEARBY_CHARACTERS = 200;
const DEPTH_STEP: Readonly<Record<string, number>> = {
  '(': 1,
  '[': 1,
  '{': 1,
  '<': 1,
  ')': -1,
  ']': -1,
  '}': -1,
  '>': -1,
};

function argumentCount(text: string, open: number, close: number): number {
  const inside = text.slice(open + 1, close);
  let depth = 0;
  let count = inside.trim() === '' ? 0 : 1;
  for (const character of inside) {
    depth += DEPTH_STEP[character] ?? 0;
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
  const close = parenthesisEnd(initializer, open);
  return (
    argumentCount(initializer, open, close) <= 1 &&
    /^\s*(?:;\s*)?$/u.test(initializer.slice(close + 1))
  );
}

/**
 * The names of the enums a file declares that hold no state: no field and no constant body, only
 * constants, constructors and methods. An enum with a field may hand mutable state out.
 */
export function enumsOf(types: readonly OutlineType[]): Set<string> {
  const parents = new Set(types.map((type) => type.parent));
  return new Set(
    types
      .filter((type) => type.kind === 'enum')
      .filter((type) => !type.members.some((member) => member.kind === 'field'))
      .filter((type) => !parents.has(type))
      .map((type) => type.name),
  );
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
 * Whether a use of a static collection keeps it unchanged after startup. Outside startup code a
 * use must be a call that returns a primitive or a string, or, when every element is immutable,
 * one that hands out elements; passing, returning or assigning it may change it later. Startup
 * code may call any method except a view, which could escape.
 */
export function collectionUseAllowed(
  clean: string,
  { at: use, length }: { readonly at: number; readonly length: number },
  { atStartup, immutables }: { readonly atStartup: boolean; readonly immutables: boolean },
): boolean {
  const end = use + length;
  if (
    FOR_EACH.test(clean.slice(Math.max(0, use - NEARBY_CHARACTERS), use)) &&
    /^\s*\)/u.test(clean.slice(end))
  ) {
    return immutables;
  }
  const method = METHOD_CALL.exec(clean.slice(end, end + NEARBY_CHARACTERS))?.[1];
  if (method === undefined) {
    return false;
  }
  if (atStartup) {
    return !VIEWS.has(method);
  }
  return SCALARS.has(method) || (immutables && ELEMENTS.has(method));
}
