import path from 'node:path';
import {
  reachableModules,
  resolveModuleSpecifier,
} from '../../../../modules/module-resolution.mts';
import { moduleReferencesOf } from '../../../../modules/module-sources.mts';
import { readLayout, perLayout } from '../../../../head-policy.mts';
import { escapeRegExp } from '../../../../../../../shared/paths/glob.mts';
import { isTestsAsAWhole } from '../../../../layout/source-root/root-paths.mts';
import { resolvesToPackageProduction } from './production-targets/package-production.mts';

function testRootPatternsFor({ testRoots }: { readonly testRoots: readonly string[] }) {
  const roots = testRoots.map(escapeRegExp).join('|');
  return {
    exempt: String.raw`/(?:${roots})/contract/|\.policy\.test\.[cm]?[jt]s$`,
    testSupport: new RegExp(
      `(?:^|/)(?:__tests__|fixtures)(?:/|$)|^(?:${roots})(?:/|$)|\\.(?:test|spec)\\.[cm]?[jt]sx?$`,
    ),
  };
}

const testRootPatterns = perLayout(testRootPatternsFor);

const relativeModule = /^\.{1,2}\//u;
const MAX_REEXPORT_DEPTH = 3;
const MAX_REEXPORTED_FILES = 50;

function resolveModule(fromFile: string, source: string): string | undefined {
  const resolved = resolveModuleSpecifier(source, fromFile);
  return resolved.kind === 'file' ? resolved.path : undefined;
}

function reexportSources(file: string): string[] {
  return moduleReferencesOf(file)
    .filter(({ reexport }) => reexport)
    .map(({ source }) => source);
}

function helperFiles(helper: string): string[] {
  const reexported = [
    ...reachableModules(helper, reexportSources, {
      maxDepth: MAX_REEXPORT_DEPTH,
      maxFiles: MAX_REEXPORTED_FILES,
    }),
  ];
  return [helper, ...reexported.map(({ file }) => file).filter((file) => file !== undefined)];
}

function helperReaches(testFile: string, source: string): boolean {
  const helper = resolveModule(testFile, source);
  return (
    helper !== undefined &&
    helperFiles(helper).some((file) =>
      moduleReferencesOf(file).some(
        (reference) => reference.runtime && isProductionModule(file, reference.source),
      ),
    )
  );
}

function isProductionModule(filename: string, source: string): boolean {
  const sourceRoot = readLayout().sourceRoots.find(
    (root) => source.includes(`/${root}/`) || source.startsWith(`${root}/`),
  );
  if (
    sourceRoot !== undefined &&
    readLayout().isSourceFile(source.slice(source.indexOf(`${sourceRoot}/`)))
  ) {
    return true;
  }
  if (resolvesToPackageProduction(filename, source)) {
    return true;
  }
  const resolved = (
    relativeModule.test(source)
      ? path.resolve(path.dirname(filename), source)
      : (resolveModule(filename, source) ?? '')
  ).replaceAll('\\', '/');
  const rootRelative = readLayout().sourcePathOf(`${resolved}/`);
  if (rootRelative === undefined) {
    return false;
  }
  return !(
    testRootPatterns().testSupport.test(rootRelative) || readLayout().isTestFile(rootRelative)
  );
}

export function reachesProduction(filename: string, source: string): boolean {
  if (isProductionModule(filename, source)) {
    return true;
  }
  return helperReaches(filename, source);
}

function exemptPatternOf(options: readonly unknown[]): string {
  const pattern: unknown = Reflect.get(Object(options[0]), 'exemptPattern');
  return typeof pattern === 'string' ? pattern : testRootPatterns().exempt;
}

export function isExemptPath(
  context: { readonly cwd: string; readonly options: readonly unknown[] },
  filename: string,
): boolean {
  const exemptTest = new RegExp(exemptPatternOf(context.options));
  const projectFile = path.relative(context.cwd, filename).replaceAll('\\', '/');
  return (
    isTestsAsAWhole(readLayout()) ||
    !(readLayout().isRunnerTestFile(projectFile) || readLayout().isRunnerTestFile(filename)) ||
    exemptTest.test(filename) ||
    readLayout().isEndToEndTest(projectFile)
  );
}
