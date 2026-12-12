import { readLayout } from '../../rules/typed/policy-views.mts';

const TEST_HELPER_PATH =
  /(?:^|\/)(?:test-support|testing|__tests__|tests?|specs?|fixtures|test-?utils)(?:\/|$)|\.(?:test|spec)\.[^/]+$/iu;

export function isOutsideTests(relativePath: string): boolean {
  const relative = relativePath.replaceAll('\\', '/');
  return (
    relative.startsWith('..') ||
    !(
      TEST_HELPER_PATH.test(relative) ||
      readLayout().isTestFile(relative) ||
      readLayout().isTestPath(relative) ||
      readLayout().isFixturePath(relative)
    )
  );
}
