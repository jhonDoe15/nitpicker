export function f(byKey: Map<string, Store[]>) { for (const x of byKey) {
  if (byKey.get(x[0])?.some((s) => s.changeable)) report(x); } }
declare function report(x: unknown): void;