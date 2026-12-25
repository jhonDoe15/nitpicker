import { relativeToRoot, rootOf } from '../../preset/layout/source-root/root-paths.mts';
import type { Layout } from '../typed/head-policy.mts';

const TESTS_FOLDER = /(?:^|\/)__tests__\/(.*)$/u;
const INTEGRATION_FOLDER =
  /(?:^|\/)(?:__)?(?:integrations?|e2e|end-to-end|functional|acceptance|system)(?:[-_]tests?)?(?:__)?\//u;
const INTEGRATION_SUFFIX = /(?:^|[./_-])(?:integration|e2e|int|it)\.(?:test|spec)\.[cm]?[jt]sx?$/u;

function belowTestRoot(file: string, layout: Layout): string | undefined {
  const root = rootOf(layout.testRoots, file);
  return root === undefined ? TESTS_FOLDER.exec(file)?.[1] : relativeToRoot(file, root);
}

export function isIntegrationTest(file: string, layout: Layout): boolean {
  const below = belowTestRoot(file, layout);
  return (
    layout.isEndToEndTest(file) ||
    INTEGRATION_SUFFIX.test(file) ||
    (below !== undefined && INTEGRATION_FOLDER.test(below))
  );
}
