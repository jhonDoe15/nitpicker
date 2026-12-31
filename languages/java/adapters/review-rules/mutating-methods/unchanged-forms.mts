const KINDS = ['list', 'set', 'map', 'queue', 'date', 'bitset'] as const;
export type Kind = (typeof KINDS)[number];
type Forms = { readonly java: string; readonly kotlin: string };

const FORMS: Readonly<Record<Kind, Forms>> = {
  list: {
    java: '`List.copyOf(x)`, `Stream.toList()` or a new `ArrayList<>(x)` filled before it is returned',
    kotlin:
      '`buildList { addAll(x); ... }`, `x + item` or `x.toMutableList()` filled before it is returned',
  },
  queue: {
    java: '`List.copyOf(x)`, `Stream.toList()` or a new `ArrayDeque<>(x)` filled before it is returned',
    kotlin: '`buildList { addAll(x); ... }` or `ArrayDeque(x)` filled before it is returned',
  },
  set: {
    java: '`Set.copyOf(x)`, `Collectors.toUnmodifiableSet()` or a new `HashSet<>(x)` filled before it is returned',
    kotlin:
      '`buildSet { addAll(x); ... }`, `x + item` or `x.toMutableSet()` filled before it is returned',
  },
  map: {
    java: '`Map.copyOf(x)`, `Collectors.toUnmodifiableMap(...)` or a new `HashMap<>(x)` filled before it is returned',
    kotlin:
      '`buildMap { putAll(x); ... }`, `x + (key to value)` or `x.toMutableMap()` filled before it is returned',
  },
  date: {
    java: 'a `java.time` value (`Instant.plus(...)`, `LocalDate.withDayOfMonth(...)`) built from it',
    kotlin:
      'a `java.time` value (`Instant.plus(...)`, `LocalDate.withDayOfMonth(...)`) built from it',
  },
  bitset: {
    java: 'a `BitSet.valueOf(x.toLongArray())` copy changed before it is returned',
    kotlin: 'a `BitSet.valueOf(x.toLongArray())` copy changed before it is returned',
  },
};

export function kindOf(kind: string): Kind {
  const known = KINDS.find((each) => each === kind);
  if (known === undefined) {
    throw new Error(`The engine named the kind ${kind} of a changed value, which has no message.`);
  }
  return known;
}

export function javaFormsOf(kind: Kind): string {
  return FORMS[kind].java;
}

export function kotlinFormsOf(kind: Kind): string {
  return FORMS[kind].kotlin;
}
