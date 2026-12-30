import path from 'node:path';
import {
  reachableModules,
  resolveModuleSpecifier,
} from '../../../../modules/module-resolution.mts';
import { moduleReferencesOf } from '../../../../modules/module-sources.mts';
import { readLayout, perLayout } from '../../../../head-policy.mts';
import { escapeRegExp } from '../../../../../../../shared/paths/glob.mts';
import { resolvesToPackageProduction } from './production-targets/package-production.mts';

function testSupportPattern({ testRoots }: { readonly testRoots: readonly string[] }) {
  const roots = testRoots.map(escapeRegExp).join('|');
  return new RegExp(
    `(?:^|/)(?:__tests__|fixtures)(?:/|$)|^(?:${roots})(?:/|$)|\\.(?:test|spec)\\.[cm]?[jt]sx?$`,
  );
}

const testSupport = perLayout(testSupportPattern);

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

function namesSourceFile(source: string): boolean {
  const layout = readLayout();
  const sourceRoot = layout.sourceRoots.find(
    (root) => source.includes(`/${root}/`) || source.startsWith(`${root}/`),
  );
  return (
    sourceRoot !== undefined && layout.isSourceFile(source.slice(source.indexOf(`${sourceRoot}/`)))
  );
}

function isProductionPath(resolved: string): boolean {
  const layout = readLayout();
  const rootRelative = layout.sourcePathOf(`${resolved.replaceAll('\\', '/')}/`);
  return !(
    rootRelative === undefined ||
    testSupport().test(rootRelative) ||
    layout.isTestFile(rootRelative)
  );
}

function isProductionModule(filename: string, source: string): boolean {
  const isRelative = relativeModule.test(source);
  if (
    namesSourceFile(source) ||
    (isRelative && isProductionPath(path.resolve(path.dirname(filename), source)))
  ) {
    return true;
  }
  return (
    resolvesToPackageProduction(filename, source) ||
    (!isRelative && isProductionPath(resolveModule(filename, source) ?? ''))
  );
}

export function reachesProduction(filename: string, source: string): boolean {
  if (isProductionModule(filename, source)) {
    return true;
  }
  return helperReaches(filename, source);
}
