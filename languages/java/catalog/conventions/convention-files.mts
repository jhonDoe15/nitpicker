export const TEST_SET_NAMES: ReadonlySet<string> = new Set(['test', 'tests', 'testFixtures']);
export const TEST_SET_SUFFIXES = ['Test', 'Tests'];

export const TEST_SOURCE_GLOB = `**/src/{${[
  ...TEST_SET_NAMES,
  ...TEST_SET_SUFFIXES.map((suffix) => `*${suffix}`),
].join(',')}}/**/`;

const SUPPORT_FOLDERS = ['test-support', 'test-utils', 'testkit', 'testing'];

export const MIN_FILES = 3;
export const SAMPLE_LIMIT = 1000;
export const FORMATTER_VERSION = /^\d+\.\d+(?:\.\d+)?$/u;

export function testAndSupportGlobs(extension: string): string[] {
  return [
    `${TEST_SOURCE_GLOB}*.${extension}`,
    `**/{${SUPPORT_FOLDERS.join(',')}}/**/*.${extension}`,
  ];
}

export const IMPORT_FORMS: { readonly minShare: number; readonly mixed: string } = {
  minShare: 0.75,
  mixed: 'wildcard',
};
