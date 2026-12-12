export function f(findings: Finding[], stores: Store[]) { for (const finding of findings) {
  if (stores.some((s) => s.changeable)) report(finding); } }
declare function report(f: Finding): void;