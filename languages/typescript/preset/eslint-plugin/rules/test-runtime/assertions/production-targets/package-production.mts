import { existsSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories } from '../../../../../../../../shared/filesystem.mts';
import { readOnce } from '../../../../../../../../shared/values/caching/frozen-reads.mts';
import { resolveModuleSpecifier } from '../../../../../modules/module-resolution.mts';
import { readLayout } from '../../../../../head-policy.mts';

const CODE_FILE = /\.[cm]?[jt]sx?$/u;
const DECLARATION_FILE = /\.d\.[cm]?ts$/u;
const TEST_SUPPORT_PATH = new RegExp(
  String.raw`(?:^|/)(?:__tests__|__mocks__|mocks|testing|test-support|test-utils|test-helpers|e2e|scripts)/|` +
    String.raw`\.(?:test|spec|e2e-spec|stories|story|config)\.[^/]+$|(?:^|/)\.[^/]*rc\.[^/]+$`,
  'u',
);
const MANIFEST = 'package.json';

const packageRootOf = readOnce((start: string): string | undefined =>
  ancestorDirectories(start).find((directory) => existsSync(path.join(directory, MANIFEST))),
);

function isInside(root: string, location: string): boolean {
  const relative = path.relative(root, location);
  return !(relative.startsWith('..') || path.isAbsolute(relative));
}

const sourceRootsIn = readOnce((root: string): readonly string[] =>
  readLayout()
    .sourceRoots.filter((sourceRoot) => sourceRoot !== '.')
    .map((sourceRoot) => ({ sourceRoot, location: path.resolve(root, sourceRoot) }))
    .filter(({ location }) => isInside(root, location) && existsSync(location))
    .map(({ sourceRoot }) => sourceRoot),
);

function outsideSourceRoots(root: string, relative: string): boolean {
  const present = sourceRootsIn(root);
  return present.length > 0 && !present.some((sourceRoot) => relative.startsWith(`${sourceRoot}/`));
}

function isTestPart(relative: string): boolean {
  const layout = readLayout();
  const [top = ''] = relative.split('/');
  return (
    layout.testRoots.includes(top) ||
    TEST_SUPPORT_PATH.test(relative) ||
    layout.isTestFile(relative) ||
    layout.isFixturePath(relative) ||
    layout.isGeneratedPath(relative)
  );
}

function isTestSupportPackage(root: string): boolean {
  const folder = path.basename(root);
  return TEST_SUPPORT_PATH.test(`${folder}/`) || readLayout().testRoots.includes(folder);
}

function isPackageProductionFile(file: string): boolean {
  const normalized = file.replaceAll('\\', '/');
  if (
    !CODE_FILE.test(normalized) ||
    DECLARATION_FILE.test(normalized) ||
    normalized.split('/').includes('node_modules')
  ) {
    return false;
  }
  const root = packageRootOf(path.dirname(file));
  if (root === undefined || isTestSupportPackage(root)) {
    return false;
  }
  const relative = path.relative(root, file).replaceAll('\\', '/');
  return !(relative.startsWith('..') || outsideSourceRoots(root, relative) || isTestPart(relative));
}

export function packageProductionFile(importer: string, source: string): string | undefined {
  const target = resolveModuleSpecifier(source, importer).path;
  return target !== undefined && isPackageProductionFile(target) ? target : undefined;
}

export function resolvesToPackageProduction(testFile: string, source: string): boolean {
  return packageProductionFile(testFile, source) !== undefined;
}
