import { readFileSync } from 'node:fs';
import { findPackageJSON } from 'node:module';
import { pathToFileURL } from 'node:url';
import type TypeScript from 'typescript';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { fieldOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';

const FIRST_MAJOR_WITH_NEW_DEFAULTS = 6;

function belowTypescript6(configPath: string): boolean {
  const version = valueOr(() => {
    const manifest = textOf(findPackageJSON('typescript', pathToFileURL(configPath)));
    return fieldOf(parseJson(readFileSync(manifest, 'utf8')), 'version');
  }, undefined);
  return Number.parseInt(textOf(version), 10) < FIRST_MAJOR_WITH_NEW_DEFAULTS;
}

function moduleSetsTarget(module: TypeScript.ModuleKind | undefined): boolean {
  const { ModuleKind } = typescriptApi();
  return module !== undefined && module >= ModuleKind.Node16 && module <= ModuleKind.NodeNext;
}

export function defaultsBeforeTypescript6({
  target,
  module,
  types,
  useDefineForClassFields,
}: TypeScript.CompilerOptions): Readonly<Record<string, unknown>> {
  const { ScriptTarget } = typescriptApi();
  const esModules = module === undefined && (target === undefined || target < ScriptTarget.ES2015);
  const assignsFields =
    target === undefined && !moduleSetsTarget(module) && useDefineForClassFields === undefined;
  return {
    ...(types === undefined ? { types: ['*'] } : {}),
    ...(esModules ? { module: 'preserve' } : {}),
    ...(assignsFields ? { useDefineForClassFields: false } : {}),
  };
}

export function olderDefaults(
  configPath: string,
  options: TypeScript.CompilerOptions,
): Readonly<Record<string, unknown>> {
  return belowTypescript6(configPath) ? defaultsBeforeTypescript6(options) : {};
}
