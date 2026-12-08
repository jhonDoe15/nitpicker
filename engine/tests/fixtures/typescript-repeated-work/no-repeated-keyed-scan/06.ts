export function f(items: Item[], byKey: Map<string, Item[]>) { let limit = 0; for (const item of items) { limit += 1;
  if (byKey.get(item.key)?.some((x) => x.size > limit)) report(item); } }
declare function report(i: Item): void;