import { realpathSync } from 'node:fs';
import path from 'node:path';
import { packageProductionFile } from '../../eslint-plugin/rules/test-runtime/assertions/production-targets/package-production.mts';
import { moduleReferencesOf as untypedModuleReferencesOf } from '../../modules/module-sources.mts';
import type { WorkspaceImport } from '../analysis-types.mts';

const moduleReferencesOf: (
  file: string,
) => readonly { readonly source: string; readonly runtime: boolean }[] = untypedModuleReferencesOf;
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
    return realpathSync(file);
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

export function workspaceImportsIn(projectRoot: string): (source: string) => WorkspaceImport[] {
  return (source) => {
    const importer = path.resolve(projectRoot, source);
    return moduleReferencesOf(importer)
      .filter((reference) => !RELATIVE_OR_ABSOLUTE.test(reference.source))
      .flatMap(({ source: specifier, runtime }) => {
        const target = packageProductionFile(importer, specifier);
        return target === undefined
          ? []
          : [{ specifier, target: path.relative(projectRoot, target), runtime }];
      });
  };
}
