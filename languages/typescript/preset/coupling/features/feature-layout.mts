import path from 'node:path';
import { fieldOf, textsOf } from '../../../../../shared/values/readers.mts';
import type { RoleLayout } from '../../../../../shared/rules/features/typed/role-types.mts';

export const FEATURES_FOLDER = 'main/features';
export const SHARED_FOLDER = 'main/shared';

function configuredRoots(layout: unknown, key: string): string[] | undefined {
  const roots = fieldOf(layout, key);
  return roots === undefined ? undefined : textsOf(roots);
}

export function typescriptFeatureLayout(
  layout: unknown,
  sourceRoots: readonly string[],
): RoleLayout {
  const sharedRoots = configuredRoots(layout, 'sharedRoots');
  const featureRoots = configuredRoots(layout, 'featureRoots');
  return {
    sharedRoots:
      sharedRoots ?? sourceRoots.map((root) => path.posix.join('**', root, SHARED_FOLDER)),
    featureRoots:
      featureRoots ?? sourceRoots.map((root) => path.posix.join('**', root, FEATURES_FOLDER)),
    sharedInsideFeatures: sharedRoots !== undefined,
  };
}
