const BROAD_LINTERS: ReadonlySet<string> = new Set(['exhaustive']);
const BROAD_GO_RULES: ReadonlySet<string> = new Set(['repeated-string-literal']);

export function isBroadGoRule(tool: string, rule: string): boolean {
  return BROAD_LINTERS.has(tool) || (tool === 'go-rules' && BROAD_GO_RULES.has(rule));
}
