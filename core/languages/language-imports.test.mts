import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { filesUnder } from '../../shared/filesystem.mts';

const PACKAGE_ROOT = path.resolve(import.meta.dirname, '../..');
const LANGUAGES = path.join(PACKAGE_ROOT, 'languages');
const REGISTRY = path.join(PACKAGE_ROOT, 'core', 'languages');

const SPECIFIER =
  /(?:^|\n)\s*(?:import|export)\b[^'";]*?\bfrom\s*['"]([^'"]+)['"]|(?<![\w'"-])import\s*\(?\s*['"]([^'"]+)['"]/g;

const SOURCE = /\.(?:mts|mjs|js|cjs)$/u;
const TEST_FOLDERS = new Set(['test-support', 'fixtures']);

function isTestCode(file: string): boolean {
  return /\.test\.m?ts$/u.test(file) || file.split(path.sep).some((part) => TEST_FOLDERS.has(part));
}

function sources(folder: string): string[] {
  return [...filesUnder(path.join(PACKAGE_ROOT, folder))].filter(
    (file) => SOURCE.test(file) && !isTestCode(file) && !file.startsWith(REGISTRY + path.sep),
  );
}

function languageImports(file: string): string[] {
  return [...readFileSync(file, 'utf8').matchAll(SPECIFIER)]
    .map((match) => match[1] ?? match[2] ?? '')
    .filter((specifier) => specifier.startsWith('.'))
    .filter((specifier) =>
      path.resolve(path.dirname(file), specifier).startsWith(LANGUAGES + path.sep),
    )
    .map((specifier) => `${path.relative(PACKAGE_ROOT, file)} imports ${specifier}`);
}

describe('language code in core and shared', () => {
  it('is imported only by core/languages, outside tests, test-support and fixtures', () => {
    expect([...sources('core'), ...sources('shared')].flatMap(languageImports)).toEqual([]);
  });
});
