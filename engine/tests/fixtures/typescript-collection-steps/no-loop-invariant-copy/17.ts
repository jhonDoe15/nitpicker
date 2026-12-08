export function f(findings: Finding[], sourceLines: string[], reports: Report[]) { for (const finding of findings) {
  reports.push({ finding, lines: [...sourceLines] }); } }