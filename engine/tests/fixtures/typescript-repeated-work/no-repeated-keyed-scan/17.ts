export function f(findings: Finding[], index: Index) { for (const finding of findings) {
  const stores = index.lookup(finding.field); if (stores.some((s) => s.changeable)) report(finding); } }
declare function report(f: Finding): void;
interface Index { lookup(key: string): Store[] }