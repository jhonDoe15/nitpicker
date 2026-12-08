export function f(byKey: Map<string, Store[]>) { for (const x of byKey.keys()) {
  if (byKey.get(x.id)?.some((s) => s.changeable)) report(x); } }
declare function report(x: Row): void;