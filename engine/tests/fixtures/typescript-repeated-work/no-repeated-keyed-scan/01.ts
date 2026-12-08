export function f(xs: Row[], byKey: Map<string, string[]>) { const seen = new Set<string>(); for (const x of xs) {
  if (byKey.get(x.key)?.some((s) => seen.has(s))) continue; seen.add(x.id); } }