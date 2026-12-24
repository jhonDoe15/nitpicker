import { escapeRegExp as untypedEscapeRegExp } from '../../../../shared/paths/glob.mts';
import { memoized } from '../../../../shared/values/caching/memoized.mts';
import {
  FEATURES_FOLDER,
  SHARED_FOLDER,
  typescriptFeatureLayout,
} from '../coupling/features/feature-layout.mts';
import { rootPattern } from '../layout/source-root/root-paths.mts';
import { SOURCE_TEST_DIRECTORIES, TEST_NAME_SUFFIXES } from '../layout/test-names/test-names.mts';
import { perLayout, perPolicy } from '../head-policy.mts';
import type { LayoutFeatures, TestPathLayout } from './typed/rule-types.mts';
import type { RoleLayout } from '../../../../shared/rules/features/typed/role-types.mts';

const escapeRegExp: (text: string) => string = untypedEscapeRegExp;

export function layoutFeaturesFor(sourceRoots: readonly string[]): LayoutFeatures {
  const sourceRoot = rootPattern(sourceRoots);
  const main = `(?:^|/)${sourceRoot}main`;
  return {
    featureRoot: `(?:^|/)${sourceRoot}${FEATURES_FOLDER}`,
    feature: `(?:^|/)${sourceRoot}${FEATURES_FOLDER}/[^/]+`,
    shared: `(?:^|/)${sourceRoot}${SHARED_FOLDER}/`,
    compositionRoot: `${main}/composition-root(?:\\.[cm]?[jt]sx?$|/)`,
  };
}

export const layoutFeatures: () => LayoutFeatures = perLayout(({ sourceRoots }) =>
  layoutFeaturesFor(sourceRoots),
);

export function testFilePathPatterns(resolved: TestPathLayout, projectRoot: string): string[] {
  const roots = rootPattern(resolved.sourceRoots);
  const colocated = resolved
    .projectCodeFiles(projectRoot, resolved.sourceRoots)
    .filter((file) => resolved.isTestFile(file) && !resolved.isTestPath(file))
    .map((file) => `(?:^|/)${escapeRegExp(file)}$`);
  return [
    `^${rootPattern(resolved.testRoots)}`,
    `(?:^|/)${roots}.*/(?:${SOURCE_TEST_DIRECTORIES.join('|')})/`,
    `(?:^|/)${roots}.*\\.(?:${TEST_NAME_SUFFIXES.join('|')})\\.`,
    ...colocated,
  ];
}

const testFilePathsIn: () => (workingDirectory: string) => string[] = perLayout(
  (layout: TestPathLayout) => memoized(() => testFilePathPatterns(layout, '.')),
);

export function testFilePaths(): string[] {
  return testFilePathsIn()(process.cwd());
}

export const featureLayout: () => RoleLayout = perPolicy((policy, { sourceRoots }) =>
  typescriptFeatureLayout(policy.layout, sourceRoots),
);
