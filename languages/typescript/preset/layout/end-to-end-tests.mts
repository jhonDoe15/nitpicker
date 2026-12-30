import { latestOnly } from '../../../../shared/values/caching/latest-only.mts';
import { resolveLayoutFor } from '../layout.mts';

const END_TO_END_NAME = /\.(?:e2e|integration)\.[^/]+$/u;
const END_TO_END_FOLDER = /^(?:e2e|integration|.+-e2e)$/u;

const layoutOf = latestOnly(
  (policy: Readonly<Record<string, unknown>>) => resolveLayoutFor(policy),
  (left, right) => left === right,
);

function underEndToEndFolder(file: string): boolean {
  return file
    .split('/')
    .slice(0, -1)
    .some((segment) => END_TO_END_FOLDER.test(segment));
}

export function isIntegrationTestFor(
  file: string | undefined,
  policy: Readonly<Record<string, unknown>>,
): boolean {
  if (file === undefined) {
    return false;
  }
  const normalized = file.replaceAll('\\', '/');
  const layout = layoutOf(policy);
  return (
    layout.isEndToEndTest(normalized) ||
    END_TO_END_NAME.test(normalized) ||
    underEndToEndFolder(normalized)
  );
}
