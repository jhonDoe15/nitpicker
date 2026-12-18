export function captured(match: readonly (string | undefined)[], index: number): string {
  return match[index] ?? '';
}

export function lookup<Key, Value>(map: ReadonlyMap<Key, Value>, key: Key, fallback: Value): Value {
  return map.get(key) ?? fallback;
}
