export function f(byField: Map<string, Store[]>, finding: Finding) { const stores = byField.get(finding.field) ?? [];
  return stores.some((s) => s.changeable); }