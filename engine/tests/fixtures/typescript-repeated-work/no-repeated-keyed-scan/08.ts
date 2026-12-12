export function f(findings: Finding[], byField: Map<string, Store[]>, field: string) {
  for (const finding of findings) { const stores = byField.get(field) ?? [];
    if (stores.some((s) => s.changeable)) report(finding); } }
declare function report(f: Finding): void;