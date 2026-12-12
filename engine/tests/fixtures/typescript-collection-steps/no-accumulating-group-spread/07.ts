export function f(groups: Map<string, string[]>) { ["a", "b"].forEach((k) => {
  groups.set(k, [...(groups.get(k) ?? []), k]); }); }