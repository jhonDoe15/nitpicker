type Scope = { readonly ids: WeakMap<object, number>; count: number };

let scope: Scope | undefined;

function idOf(current: Scope, part: object): number {
  const known = current.ids.get(part);
  if (known !== undefined) {
    return known;
  }
  current.count += 1;
  current.ids.set(part, current.count);
  return current.count;
}

function keyOf(current: Scope, parts: readonly unknown[]): string {
  return JSON.stringify(
    parts.map((part) =>
      typeof part === 'object' && part !== null ? { id: idOf(current, part) } : part,
    ),
  );
}

export function withSharedInputs<T>(run: () => T): T {
  const outer = scope;
  scope = { ids: new WeakMap(), count: 0 };
  try {
    return run();
  } finally {
    scope = outer;
  }
}

export function sharedWithin<Args extends readonly unknown[], Result>(
  build: (...args: Args) => Result,
  keyParts: (...args: Args) => readonly unknown[],
): (...args: Args) => Result {
  const builtIn = new WeakMap<Scope, Map<string, NonNullable<Result>>>();
  return (...args) => {
    const current = scope;
    if (current === undefined) {
      return build(...args);
    }
    const built = builtIn.get(current) ?? new Map<string, NonNullable<Result>>();
    builtIn.set(current, built);
    const key = keyOf(current, keyParts(...args));
    const known = built.get(key);
    if (known !== undefined) {
      return known;
    }
    const made = build(...args);
    if (made !== undefined && made !== null) {
      built.set(key, made);
    }
    return made;
  };
}
