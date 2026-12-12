export function f(findings: Finding[], text: string) { const lines = text.split("\n");
  return findings.map((finding) => ({ finding, lines: lines.slice() })); }