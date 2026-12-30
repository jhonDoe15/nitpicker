import { AsyncLocalStorage } from 'node:async_hooks';

type Known<Value> = { readonly value: Value };

const frozenPhase = new AsyncLocalStorage<object>();

/**
 * Runs `read` with every answer of a `readOnce` function kept until it returns. Only for work that asks about many
 * files of a tree nothing writes to meanwhile: a file changed during the call is not seen.
 */
export function withFrozenReads<Result>(read: () => Result): Result {
  return frozenPhase.run(frozenPhase.getStore() ?? {}, read);
}

/** `compute`, which reads the disk, asked once per key within `withFrozenReads` and every time outside it. */
export function readOnce<Key, Value>(compute: (key: Key) => Value): (key: Key) => Value {
  const kept = new WeakMap<object, Map<Key, Known<Value>>>();
  return (key) => {
    const phase = frozenPhase.getStore();
    if (phase === undefined) {
      return compute(key);
    }
    const own = kept.get(phase) ?? new Map<Key, Known<Value>>();
    kept.set(phase, own);
    const known = own.get(key) ?? { value: compute(key) };
    own.set(key, known);
    return known.value;
  };
}
