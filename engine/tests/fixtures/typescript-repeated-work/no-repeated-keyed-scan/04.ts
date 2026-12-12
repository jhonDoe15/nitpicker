export function f(byField: Map<string, Store[]>, fields: string[]) { for (const field of new Set(fields)) {
  if (byField.get(field)?.some((s) => s.changeable)) report(field); } }
declare function report(f: string): void;