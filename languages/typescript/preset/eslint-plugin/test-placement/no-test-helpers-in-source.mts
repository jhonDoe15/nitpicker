import path from 'node:path';

const TEST_SUPPORT_DIRECTORY = 'test-support';
const HELPER_DIRECTORIES = new Set([
  'testing',
  'test-utils',
  'test-helpers',
  TEST_SUPPORT_DIRECTORY,
  'test-fixtures',
  'fixtures',
  '__fixtures__',
  '__mocks__',
]);
const HELPER_STEM = /^(?:.*[-.])?(?:test-utils|test-helpers|test-support|fixtures)$/u;

export function helperName(
  filename: string,
  { colocated }: { readonly colocated: boolean },
): string | undefined {
  const parts = filename.replaceAll('\\', '/').split('/');
  const directories = parts.slice(0, -1);
  if (colocated && directories.includes(TEST_SUPPORT_DIRECTORY)) {
    return undefined;
  }
  const directory = directories.find((part) => HELPER_DIRECTORIES.has(part));
  if (directory !== undefined) {
    return `${directory}/`;
  }
  const { name, base } = path.posix.parse(parts.join('/'));
  return HELPER_STEM.test(name) ? base : undefined;
}
