import { existsSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories as untypedAncestorDirectories } from '../../../../../../../../shared/filesystem.mts';
import { resolveModuleSpecifier as untypedResolveModuleSpecifier } from '../../../../../modules/module-resolution.mts';
import { readLayout } from '../../../typed/policy-views.mts';
import { defaultResolvedLayout } from '../../../../../layout.mts';
import { isProjectRoot } from '../../../../../layout/source-root/root-paths.mts';

const resolveModuleSpecifier: (
  written: string,
  containingFile: string,
) => { readonly kind: string; readonly path?: string | undefined } = untypedResolveModuleSpecifier;

const ancestorDirectories: (directory: string) => string[] = untypedAncestorDirectories;

const CODE_FILE = /\.[cm]?[jt]sx?$/u;
const DECLARATION_FILE = /\.d\.[cm]?ts$/u;
const TEST_SUPPORT_PATH = new RegExp(
  String.raw`(?:^|/)(?:__tests__|__mocks__|mocks|testing|test-support|test-utils|test-helpers|e2e|scripts)/|` +
    String.raw`\.(?:test|spec|e2e-spec|stories|story|config)\.[^/]+$|(?:^|/)\.[^/]*rc\.[^/]+$`,
  'u',
);
const MANIFEST = 'package.json';

function packageRootOf(start: string): string | undefined {
  return ancestorDirectories(start).find((directory) => existsSync(path.join(directory, MANIFEST)));
}

function isInside(root: string, location: string): boolean {
  const relative = path.relative(root, location);
  return !(relative.startsWith('..') || path.isAbsolute(relative));
}

function outsideSourceRoots(root: string, relative: string): boolean {
  const present = readLayout()
    .sourceRoots.filter((sourceRoot) => sourceRoot !== '.')
    .map((sourceRoot) => ({ sourceRoot, location: path.resolve(root, sourceRoot) }))
    .filter(({ location }) => isInside(root, location) && existsSync(location));
  return (
    present.length > 0 && !present.some(({ sourceRoot }) => relative.startsWith(`${sourceRoot}/`))
  );
}

function layoutJudging(file: string) {
  const layout = readLayout();
  const siblingOfTestPackage =
    layout.testRoots.some(isProjectRoot) && !isInside(process.cwd(), file);
  return siblingOfTestPackage ? defaultResolvedLayout : layout;
}

function isTestPart(file: string, relative: string): boolean {
  const layout = layoutJudging(file);
  const [top = ''] = relative.split('/');
  return (
    layout.testRoots.includes(top) ||
    TEST_SUPPORT_PATH.test(relative) ||
    layout.isTestFile(relative) ||
    layout.isFixturePath(relative) ||
    layout.isGeneratedPath(relative)
  );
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
  if (root === undefined) {
    return false;
  }
  const relative = path.relative(root, file).replaceAll('\\', '/');
  return !(
    relative.startsWith('..') ||
    outsideSourceRoots(root, relative) ||
    isTestPart(file, relative)
  );
}

export function resolvesToPackageProduction(testFile: string, source: string): boolean {
  const target = resolveModuleSpecifier(source, testFile).path;
  return target !== undefined && isPackageProductionFile(target);
}
