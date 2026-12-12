const GLOB_SYNTAX = /[\\*?[\]{}()!+@#]/gu;
const FIXTURE_FOLDERS = ['fixtures', '__fixtures__', '__testfixtures__', 'test-cases', 'testdata'];
const FIXTURE_FILE = String.raw`[^/]+\.(?:actual|expected)\.[^/]+|[^/]+\.(?:bundle|min)\.[cm]?js`;
const CODEMOD_CASE_FILE = String.raw`[^/]+\.test/(?:actual|expected)\.[^/]+`;

export const FIXTURE_PATH = new RegExp(
  `(?:^|/)(?:(?:${FIXTURE_FOLDERS.join('|')})/|(?:${CODEMOD_CASE_FILE}|${FIXTURE_FILE})$)`,
  'u',
);

export const FIXTURE_GLOBS = [
  ...FIXTURE_FOLDERS.map((folder) => `**/${folder}/**/*`),
  '**/*.{actual,expected}.*',
  '**/*.test/{actual,expected}.*',
  '**/*.{bundle,min}.{js,cjs,mjs}',
];

export function literalGlob(file: string): string {
  return file.replaceAll(GLOB_SYNTAX, (character) => `\\${character}`);
}

export function lintIgnoredGlobs(
  excludedGlobs: readonly string[],
  generatedFiles: readonly string[],
): string[] {
  return [...new Set([...excludedGlobs, ...FIXTURE_GLOBS, ...generatedFiles.map(literalGlob)])];
}
