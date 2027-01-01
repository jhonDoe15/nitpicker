import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { ancestorDirectories } from '../../../../../../../../shared/filesystem.mts';
import {
  packageNameOf,
  resolveModuleSpecifier,
} from '../../../../../modules/module-resolution.mts';
import { readLayout } from '../../../../../head-policy.mts';
import { readJsonc } from '../../../../../modules/tsconfig-files.mts';
import { fieldsOf } from '../../../../../../../../shared/values/readers.mts';
import { sourceCandidates } from '../../../../../modules/package-targets/entry-targets.mts';
import { runtimeTargets } from '../../../../../modules/package-targets/runtime-targets.mts';

const INSTALLED = 'node_modules';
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

function isInRepository(importer: string, location: string): boolean {
  const repository = ancestorDirectories(path.dirname(importer)).find((directory) =>
    existsSync(path.join(directory, '.git')),
  );
  return repository === undefined || isInside(realpathSync(repository), location);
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
    normalized.split('/').includes(INSTALLED)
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
  const resolved = resolveModuleSpecifier(source, importer);
  if (resolved.kind === 'package') {
    return linkedProductionFile(importer, source, resolved.path);
  }
  const target = resolved.path;
  return target !== undefined && isPackageProductionFile(target) ? target : undefined;
}

function linkedRootOf(
  importer: string,
  source: string,
  target: string | undefined,
): string | undefined {
  const name = packageNameOf(source);
  const linked = ancestorDirectories(path.dirname(importer))
    .map((directory) => path.join(directory, INSTALLED, name))
    .find((directory) => existsSync(path.join(directory, MANIFEST)));
  if (linked !== undefined) {
    return realpathSync(linked);
  }
  return target === undefined ? undefined : packageRootOf(path.dirname(target));
}

function linkedProductionFile(
  importer: string,
  source: string,
  target: string | undefined,
): string | undefined {
  const name = packageNameOf(source);
  const root = linkedRootOf(importer, source, target);
  if (root === undefined) {
    return undefined;
  }
  if (
    root.split(path.sep).includes(INSTALLED) ||
    isTestSupportPackage(root) ||
    !isInRepository(importer, root)
  ) {
    return undefined;
  }
  const fields = fieldsOf(readJsonc(path.join(root, MANIFEST)));
  return runtimeTargets(fields, source.slice(name.length + 1))
    .flatMap(sourceCandidates)
    .map((candidate) => path.resolve(root, candidate))
    .find(
      (candidate) =>
        isInside(root, candidate) && existsSync(candidate) && isPackageProductionFile(candidate),
    );
}

export function resolvesToPackageProduction(testFile: string, source: string): boolean {
  return packageProductionFile(testFile, source) !== undefined;
}
