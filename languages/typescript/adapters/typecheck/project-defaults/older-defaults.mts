import { readdirSync, readFileSync } from 'node:fs';
import { findPackageJSON } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import type TypeScript from 'typescript';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { WITHOUT_PACKAGE_EXPORTS } from '../../../typescript-api/typescript7-options.mts';
import { fieldOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import { ancestorDirectories } from '../../../../../shared/filesystem.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';

const FIRST_MAJOR_WITH_NEW_DEFAULTS = 6;
const LIB_PACKAGE = /^lib-/u;

function belowTypescript6(configPath: string): boolean {
  const version = valueOr(() => {
    const manifest = findPackageJSON('typescript', pathToFileURL(configPath));
    return manifest === undefined
      ? undefined
      : fieldOf(parseJson(readFileSync(manifest, 'utf8')), 'version');
  }, undefined);
  return Number.parseInt(textOf(version), 10) < FIRST_MAJOR_WITH_NEW_DEFAULTS;
}

function installedTypescriptPackages(directory: string): string[] {
  return valueOr(() => readdirSync(path.join(directory, 'node_modules/@typescript')), []);
}

function hasReplacedLibs(directory: string): boolean {
  return ancestorDirectories(directory).some((ancestor) =>
    installedTypescriptPackages(ancestor).some((name) => LIB_PACKAGE.test(name)),
  );
}

export function defaultsBeforeTypescript6(
  {
    target,
    module,
    moduleResolution,
    types,
    useDefineForClassFields,
    libReplacement,
  }: TypeScript.CompilerOptions,
  directory: string,
): Readonly<Record<string, unknown>> {
  const { ModuleKind, ScriptTarget } = typescriptApi();
  const esModules = module === undefined && (target === undefined || target < ScriptTarget.ES2015);
  const moduleSetsTarget =
    module !== undefined && module >= ModuleKind.Node16 && module <= ModuleKind.NodeNext;
  const assignsFields =
    target === undefined && !moduleSetsTarget && useDefineForClassFields === undefined;
  const resolvesLikeNode10 =
    moduleResolution === undefined && (esModules || module === ModuleKind.CommonJS);
  return {
    ...(types === undefined ? { types: ['*'] } : {}),
    ...(esModules ? { module: 'preserve' } : {}),
    ...(resolvesLikeNode10 ? WITHOUT_PACKAGE_EXPORTS : {}),
    ...(libReplacement === undefined && hasReplacedLibs(directory) ? { libReplacement: true } : {}),
    ...(assignsFields ? { useDefineForClassFields: false } : {}),
  };
}

export function olderDefaults(
  configPath: string,
  options: TypeScript.CompilerOptions,
): Readonly<Record<string, unknown>> {
  return belowTypescript6(configPath)
    ? defaultsBeforeTypescript6(options, path.dirname(configPath))
    : {};
}

export function importsWithoutInterop(
  configPath: string,
  { esModuleInterop, module }: TypeScript.CompilerOptions,
): boolean {
  if (esModuleInterop !== undefined) {
    return !esModuleInterop;
  }
  return (
    (module === undefined || module < typescriptApi().ModuleKind.Node16) &&
    belowTypescript6(configPath)
  );
}
