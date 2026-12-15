import {
  PARENTHESES as PARENTHESES_UNTYPED,
  balancedEnd as balancedEndUntyped,
} from '../../../../../shared/source-text/brackets/balanced.mts';

const PARENTHESES: readonly string[] = PARENTHESES_UNTYPED;
const balancedEnd: (text: string, open: number, brackets: readonly string[]) => number =
  balancedEndUntyped;

/**
 * Which uses of a static collection leave it unchanged. Outside startup code a use must call a
 * method that only reads the collection; anything else (a mutator, a view such as keySet() whose
 * changes write through, passing or returning the collection, assigning it) may change it later
 * on a request thread. A read that returns an element counts only when the element is not then
 * used as a receiver or passed on, since `get(k).add(v)` changes what the collection holds.
 * Startup code may call any method except a view, which could escape.
 */
const READS = new Set([
  'ceiling',
  'ceilingEntry',
  'ceilingKey',
  'comparator',
  'contains',
  'containsAll',
  'containsKey',
  'containsValue',
  'element',
  'equals',
  'first',
  'firstEntry',
  'firstKey',
  'floor',
  'floorEntry',
  'floorKey',
  'forEach',
  'get',
  'getFirst',
  'getLast',
  'getOrDefault',
  'hashCode',
  'higher',
  'higherEntry',
  'higherKey',
  'indexOf',
  'isEmpty',
  'last',
  'lastEntry',
  'lastIndexOf',
  'lastKey',
  'lower',
  'lowerEntry',
  'lowerKey',
  'parallelStream',
  'peek',
  'peekFirst',
  'peekLast',
  'size',
  'stream',
  'toArray',
  'toString',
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
/** Reads that return what the collection holds rather than a count, a test or a copy. */
const ELEMENTS = /^(?:ceiling|element|first|floor|get|higher|last|lower|peek)/u;
const METHOD_CALL = /^\s*\.\s*([A-Za-z_$][\w$]*)\s*\(/u;
/** A LinkedHashMap built with an access-order flag, or a WeakHashMap: reads may change them. */
const WEAK = /\bWeakHashMap\b/u;
const LINKED = /\bnew\s+LinkedHashMap\s*(?:<[^()]*>)?\s*\(/gu;

/** How many arguments the call whose parenthesis opens at an offset passes, at depth 0. */
function argumentCount(text: string, open: number): number {
  let depth = 0;
  let count = 1;
  for (let at = open + 1; at < balancedEnd(text, open, PARENTHESES); at += 1) {
    const character = text.charAt(at);
    depth += '([{<'.includes(character) ? 1 : ')]}>'.includes(character) ? -1 : 0;
    count += depth === 0 && character === ',' ? 1 : 0;
  }
  return count;
}

/** Whether a collection initializer builds one whose reads change it. */
export function changesOnRead(initializer: string): boolean {
  return (
    WEAK.test(initializer) ||
    [...initializer.matchAll(LINKED)].some(
      (match) => argumentCount(initializer, match.index + match[0].length - 1) === 3,
    )
  );
}

/** Whether the result of a call that ends just before an offset is a receiver or an argument. */
function passedOn(clean: string, use: number, after: number): boolean {
  const next = clean.slice(after).trimStart().charAt(0);
  const previous = clean.slice(0, use).trimEnd().slice(-1);
  return '.['.includes(next) || ('(,'.includes(previous) && ',)'.includes(next));
}

/**
 * Whether the use of a collection named at an offset, with a name of a length, is allowed, in
 * startup code or not.
 */
export function collectionUseAllowed(
  clean: string,
  use: number,
  length: number,
  atStartup: boolean,
): boolean {
  const end = use + length;
  const call = METHOD_CALL.exec(clean.slice(end, end + 200));
  const method = call?.[1];
  if (call === null || method === undefined) {
    return false;
  }
  if (atStartup) {
    return !VIEWS.has(method);
  }
  const open = end + call[0].length - 1;
  const after = balancedEnd(clean, open, PARENTHESES) + 1;
  return READS.has(method) && !(ELEMENTS.test(method) && passedOn(clean, use, after));
}
