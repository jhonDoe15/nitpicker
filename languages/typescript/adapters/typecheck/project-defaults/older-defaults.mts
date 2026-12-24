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
    const manifest = findPackageJSON('typescript', pathToFileURL(configPath));
    return manifest === undefined
      ? undefined
      : fieldOf(parseJson(readFileSync(manifest, 'utf8')), 'version');
  }, undefined);
  return Number.parseInt(textOf(version), 10) < FIRST_MAJOR_WITH_NEW_DEFAULTS;
}

export function olderDefaults(
  configPath: string,
  options: TypeScript.CompilerOptions,
): Readonly<Record<string, unknown>> {
  if (!belowTypescript6(configPath)) {
    return {};
  }
  const { ScriptTarget } = typescriptApi();
  const { target, module, types, useDefineForClassFields } = options;
  const commonJs = module === undefined && (target ?? ScriptTarget.ES5) < ScriptTarget.ES2015;
  return {
    ...(types === undefined ? { types: ['*'] } : {}),
    ...(commonJs ? { module: 'commonjs' } : {}),
    ...(target === undefined && useDefineForClassFields === undefined
      ? { useDefineForClassFields: false }
      : {}),
  };
}
