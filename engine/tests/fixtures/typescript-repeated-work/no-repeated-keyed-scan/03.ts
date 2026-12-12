export function f(byField: Map<string, Store[]>) { for (const field of byField.keys()) {
  if (byField.get(field)?.some((s) => s.changeable)) report(field); } }
declare function report(f: string): void;