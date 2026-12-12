export function f(findings: Finding[], byField: Map<string, Store[]>) { for (const finding of findings) {
  const stores = byField.get(finding.field) ?? []; if (stores.some((s) => s.line > finding.line)) report(finding); } }
declare function report(f: Finding): void;