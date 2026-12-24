import { readFileSync } from 'node:fs';
import { findPackageJSON } from 'node:module';
import { pathToFileURL } from 'node:url';
import { fieldOf, parseJson, textOf } from '../../../../../shared/values/readers.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';

const FIRST_MAJOR_WITHOUT_DEFAULT_TYPES = 6;

export function loadsEveryTypesPackage(configPath: string): boolean {
  const version = valueOr(() => {
    const manifest = findPackageJSON('typescript', pathToFileURL(configPath));
    return manifest === undefined
      ? undefined
      : fieldOf(parseJson(readFileSync(manifest, 'utf8')), 'version');
  }, undefined);
  return Number.parseInt(textOf(version), 10) < FIRST_MAJOR_WITHOUT_DEFAULT_TYPES;
}
