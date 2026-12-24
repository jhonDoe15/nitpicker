import { lastSegment } from '../../../scan/typed/last-segment.mts';
import { typeArguments, typeName } from '../spring-names.mts';
import { BEAN_FACTORIES } from '../spring-types.mts';
import type { SpringView } from '../typed/spring-shapes.mts';

const MAPS = new Set([
  'Map',
  'MutableMap',
  'HashMap',
  'LinkedHashMap',
  'TreeMap',
  'SortedMap',
  'NavigableMap',
  'ConcurrentHashMap',
]);
const COLLECTIONS = new Set([
  ...MAPS,
  'List',
  'MutableList',
  'ArrayList',
  'LinkedList',
  'Set',
  'MutableSet',
  'HashSet',
  'LinkedHashSet',
  'SortedSet',
  'NavigableSet',
  'TreeSet',
  'Collection',
  'MutableCollection',
  'Iterable',
  'MutableIterable',
  'Sequence',
  'Array',
  'Queue',
  'Deque',
  'ArrayDeque',
  'Stream',
  'Iterator',
  'IntRange',
  'LongRange',
  'Page',
  'Slice',
  'Streamable',
]);
const ENTRIES = new Set(['Entry', 'MutableEntry']);
const COMPONENTS = new Map([
  ['Pair', ['first', 'second']],
  ['Triple', ['first', 'second', 'third']],
  ['IndexedValue', ['index', 'value']],
]);
const PAGES = new Set(['Page', 'Slice']);

export function simpleName(type: string | undefined): string {
  return lastSegment(typeName(type));
}

export function isCollectionType(type: string | undefined): boolean {
  return type !== undefined && COLLECTIONS.has(simpleName(type));
}

export function isMapType(type: string | undefined): boolean {
  return type !== undefined && MAPS.has(simpleName(type));
}

export function elementOf(type: string | undefined): string | undefined {
  const [first, second] = typeArguments(type);
  if (isMapType(type)) {
    return `Map.Entry<${first ?? 'Any'},${second ?? 'Any'}>`;
  }
  return first;
}

function componentNames(type: string | undefined): string[] | undefined {
  const name = simpleName(type);
  return ENTRIES.has(name) ? ['key', 'value'] : COMPONENTS.get(name);
}

function fieldType(type: string, names: string[], field: string | undefined): string | undefined {
  const types =
    simpleName(type) === 'IndexedValue' ? ['Int', ...typeArguments(type)] : typeArguments(type);
  return field === undefined ? undefined : types[names.indexOf(field)];
}

export function componentOf(type: string | undefined, component: number): string | undefined {
  if (type === undefined) {
    return undefined;
  }
  const names = componentNames(type);
  if (names !== undefined) {
    return fieldType(type, names, names[component - 1]);
  }
  return isCollectionType(type) && !isMapType(type) ? typeArguments(type)[0] : undefined;
}

function mapView(ownerType: string, member: string): string | undefined {
  const [key, value] = typeArguments(ownerType);
  const views = new Map([
    ['keys', `Set<${key ?? 'Any'}>`],
    ['values', `Collection<${value ?? 'Any'}>`],
    ['entries', `Set<Map.Entry<${key ?? 'Any'},${value ?? 'Any'}>>`],
  ]);
  return views.get(member);
}

function libraryView(ownerType: string, member: string): string | undefined {
  if (isMapType(ownerType)) {
    return mapView(ownerType, member);
  }
  return PAGES.has(simpleName(ownerType)) && member === 'content'
    ? `List<${typeArguments(ownerType)[0] ?? 'Any'}>`
    : undefined;
}

export function memberOf(view: SpringView, ownerType: string, member: string): string | undefined {
  const viewed = libraryView(ownerType, member);
  if (viewed !== undefined) {
    return viewed;
  }
  const names = componentNames(ownerType);
  if (names?.includes(member)) {
    return fieldType(ownerType, names, member);
  }
  if (member === 'environment' && view.is(ownerType, BEAN_FACTORIES)) {
    return 'org.springframework.core.env.Environment';
  }
  return view.memberTypeOf(ownerType, member);
}
