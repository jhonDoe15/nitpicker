import { existsSync, readFileSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { packageProductionFile } from '../../eslint-plugin/rules/test-runtime/assertions/production-targets/package-production.mts';
import { moduleReferencesOf } from '../../modules/module-sources.mts';
import { memoized } from '../../../../../shared/values/caching/memoized.mts';
import type { WorkspaceImport } from '../analysis-types.mts';
import { writtenSpecifiers } from './written-specifiers.mts';

const RELATIVE_OR_ABSOLUTE = /^[./]/u;

const CODE_FILE = /\.[cm]?[jt]sx?$/u;
const DECLARATION_FILE = /\.d\.[cm]?ts$/u;
const TEST_FOLDER = new RegExp(
  String.raw`(?:^|/)(?:test|tests|__tests__|__mocks__|mocks|testing|testdata|e2e|fixtures|__fixtures__|` +
    String.raw`test-support|test-utils|scripts)/`,
  'u',
);
const TEST_NAME =
  /\.(?:test|spec|e2e-spec|stories|story|config)\.[^/]+$|(?:^|\/)\.[^/]*rc\.[^/]+$/u;

function realPathOf(file: string): string | undefined {
  try {
    return realpathSync.native(file);
  } catch (error) {
    if (error instanceof Error && 'code' in error) {
      return undefined;
    }
    throw error;
  }
}

export function workspaceSourceIn(projectRoot: string): (source: string) => boolean {
  const root = realPathOf(projectRoot) ?? projectRoot;
  return (source) => {
    const real = realPathOf(path.resolve(projectRoot, source));
    if (real === undefined) {
      return false;
    }
    const relative = path.relative(root, real).replaceAll('\\', '/');
    return (
      relative.startsWith('../') &&
      CODE_FILE.test(relative) &&
      !DECLARATION_FILE.test(relative) &&
      !relative.split('/').includes('node_modules') &&
      !TEST_FOLDER.test(relative.replace(/^(?:\.\.\/)+/u, '')) &&
      !TEST_NAME.test(relative)
    );
  };
}

type ProductionFileOf = (importer: string) => (specifier: string) => string | undefined;

function productionFiles(): ProductionFileOf {
  const byFolder = memoized((_folderAndExtension: string) => new Map<string, string | undefined>());
  return (importer) => {
    const known = byFolder(`${path.dirname(importer)}\0${path.extname(importer)}`);
    return (specifier) => {
      if (!known.has(specifier)) {
        known.set(specifier, packageProductionFile(importer, specifier));
      }
      return known.get(specifier);
    };
  };
}

function textOf(importer: string): string | undefined {
  return existsSync(importer) ? readFileSync(importer, 'utf8') : undefined;
}

function mayNamePackageProduction(
  text: string,
  productionFileOf: (specifier: string) => string | undefined,
): boolean {
  const specifiers = writtenSpecifiers(text);
  return (
    specifiers === undefined ||
    [...specifiers].some(
      (specifier) =>
        !RELATIVE_OR_ABSOLUTE.test(specifier) && productionFileOf(specifier) !== undefined,
    )
  );
}

/**
 * The imports of a file that reach another workspace package. `sourceTexts` holds the texts already read, by path in
 * the project. Files of one folder share each looked-up package name.
 */
export function workspaceImportsIn(
  projectRoot: string,
  sourceTexts: ReadonlyMap<string, string> = new Map(),
): (source: string) => WorkspaceImport[] {
  const productionFilesFor = productionFiles();
  return (source) => {
    const importer = path.resolve(projectRoot, source);
    const productionFileOf = productionFilesFor(importer);
    const text = sourceTexts.get(source) ?? textOf(importer);
    if (text === undefined || !mayNamePackageProduction(text, productionFileOf)) {
      return [];
    }
    return moduleReferencesOf(importer)
      .filter((reference) => !RELATIVE_OR_ABSOLUTE.test(reference.source))
      .flatMap(({ source: specifier, runtime }) => {
        const target = productionFileOf(specifier);
        return target === undefined
          ? []
          : [{ specifier, target: path.relative(projectRoot, target), runtime }];
      });
  };
}
