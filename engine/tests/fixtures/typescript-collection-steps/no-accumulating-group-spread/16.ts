export function f(xs: Row[], groups: Map<string, Row[]>, store: Store) { for (const x of xs) {
  store.put(x.k, [...(groups.get(x.k) ?? []), x]); } }
interface Store { put(key: string, rows: Row[]): void }