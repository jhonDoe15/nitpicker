type Latest<Key, Value> = { readonly key: Key; readonly value: Value };

export function latestOnly<Key, Value>(
  compute: (key: Key) => Value,
  isSame: (left: Key, right: Key) => boolean,
): (key: Key) => Value {
  const kept: { latest: Latest<Key, Value> | undefined } = { latest: undefined };
  return (key: Key) => {
    const known = kept.latest;
    if (known !== undefined && isSame(known.key, key)) {
      return known.value;
    }
    const value = compute(key);
    kept.latest = { key, value };
    return value;
  };
}
