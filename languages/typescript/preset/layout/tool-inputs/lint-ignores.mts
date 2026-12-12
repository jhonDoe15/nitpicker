const GLOB_SYNTAX = /[\\*?[\]{}()!+@]/gu;

export function literalGlob(file: string): string {
  return file.replaceAll(GLOB_SYNTAX, (character) => `\\${character}`);
}

export function lintIgnoredGlobs(
  excludedGlobs: readonly string[],
  generatedFiles: readonly string[],
): string[] {
  return [...new Set([...excludedGlobs, ...generatedFiles.map(literalGlob)])];
}
