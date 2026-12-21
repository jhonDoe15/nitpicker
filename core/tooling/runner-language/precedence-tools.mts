export const PROJECT_TOOL_CONFIGS: ReadonlyMap<string, string> = new Map([
  ['pmd', 'config/pmd/ruleset.xml'],
  ['checkstyle', 'config/checkstyle/checkstyle.xml'],
]);

export const BUILD_DECLARED_TOOLS: readonly string[] = ['spotbugs', 'errorprone', 'pit', 'tests'];

const STYLE_TOOLS = new Map([
  ['python', ['ruff', 'black', 'pyright', 'mypy', 'mutmut', 'coverage', 'tests']],
  ['kotlin', ['ktlint', 'ktfmt', 'detekt']],
  ['go', ['gofumpt', 'goimports', 'staticcheck']],
]);

export function styleToolsOf(preset: string): string[] {
  return STYLE_TOOLS.get(preset) ?? [];
}

function styleToolNames() {
  return [...STYLE_TOOLS.values()].flat();
}

export function precedenceToolNames(): string[] {
  return [
    ...new Set([...PROJECT_TOOL_CONFIGS.keys(), ...BUILD_DECLARED_TOOLS, ...styleToolNames()]),
  ];
}
