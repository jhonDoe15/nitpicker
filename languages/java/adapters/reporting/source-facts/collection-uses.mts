/**
 * Which uses of a static collection leave it unchanged. Outside startup code a use must call a
 * method that only reads the collection; anything else (a mutator, a view such as keySet() whose
 * changes write through, passing or returning the collection, assigning it) may change it later
 * on a request thread. Startup code may call any method except a view, which could escape.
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
const METHOD_CALL = /^\s*\.\s*([A-Za-z_$][\w$]*)\s*\(/u;

/** Whether the use of a collection that ends at an offset is allowed, in startup code or not. */
export function collectionUseAllowed(clean: string, end: number, atStartup: boolean): boolean {
  const method = METHOD_CALL.exec(clean.slice(end, end + 200))?.[1];
  if (method === undefined) {
    return false;
  }
  return atStartup ? !VIEWS.has(method) : READS.has(method);
}
