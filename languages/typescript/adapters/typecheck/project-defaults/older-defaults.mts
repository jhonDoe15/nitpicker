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
    const manifest = textOf(findPackageJSON('typescript', pathToFileURL(configPath)));
    return fieldOf(parseJson(readFileSync(manifest, 'utf8')), 'version');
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

function modulesBeforeTypescript6({
  target,
  module,
  moduleResolution,
}: TypeScript.CompilerOptions): Readonly<Record<string, unknown>> {
  const { ModuleKind, ScriptTarget } = typescriptApi();
  const usesCommonJs =
    module === undefined && (target === undefined || target < ScriptTarget.ES2015);
  const resolvesLikeNode10 =
    moduleResolution === undefined && (usesCommonJs || module === ModuleKind.CommonJS);
  return {
    ...(usesCommonJs ? { module: 'preserve' } : {}),
    ...(resolvesLikeNode10 ? WITHOUT_PACKAGE_EXPORTS : {}),
  };
}

function moduleSetsTarget(module: TypeScript.ModuleKind | undefined): boolean {
  const { ModuleKind } = typescriptApi();
  return module !== undefined && module >= ModuleKind.Node16 && module <= ModuleKind.NodeNext;
}

function assignsFields({
  target,
  module,
  useDefineForClassFields,
}: TypeScript.CompilerOptions): boolean {
  return target === undefined && !moduleSetsTarget(module) && useDefineForClassFields === undefined;
}

export function defaultsBeforeTypescript6(
  options: TypeScript.CompilerOptions,
  directory: string,
): Readonly<Record<string, unknown>> {
  const replacesLibs = options.libReplacement === undefined && hasReplacedLibs(directory);
  return {
    ...(options.types === undefined ? { types: ['*'] } : {}),
    ...modulesBeforeTypescript6(options),
    ...(replacesLibs ? { libReplacement: true } : {}),
    ...(assignsFields(options) ? { useDefineForClassFields: false } : {}),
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
