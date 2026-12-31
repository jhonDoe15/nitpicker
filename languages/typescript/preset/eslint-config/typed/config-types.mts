import type { Linter } from 'eslint';

function isLinterConfig(entry: object): entry is Linter.Config {
  return !Array.isArray(entry);
}

export function linterConfigs(entries: readonly object[]): Linter.Config[] {
  return entries.filter(isLinterConfig);
}
