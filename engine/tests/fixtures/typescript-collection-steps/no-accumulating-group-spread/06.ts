export function f(groups: Map<string, string[]>) { for (const k of ["a", "b"]) {
  groups.set(k, [...(groups.get(k) ?? []), k]); } }