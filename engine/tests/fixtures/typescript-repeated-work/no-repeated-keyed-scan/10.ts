export function f(findings: Finding[]) { for (const finding of findings) { const byField = index(finding);
  if (byField.get(finding.field)?.some((s) => s.changeable)) report(finding); } }
declare function index(f: Finding): Map<string, Store[]>;
declare function report(f: Finding): void;