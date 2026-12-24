import { mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, expect, it } from 'vitest';
import { fieldOf, objectOf, parseJson, textOf } from '../../../shared/values/readers.mts';
import { PACKAGE_ROOT, resolveTool } from '../tool-resolution.mts';
import { shippedCompilerManifest } from './shipped-compiler.mts';

const temporaryRoots: string[] = [];
afterEach(() => {
  for (const root of temporaryRoots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function manifestAt(file: string): unknown {
  return parseJson(readFileSync(file, 'utf8'));
}

function entriesOf(manifest: unknown, field: string): [string, string][] {
  const entries = fieldOf(manifest, field);
  return Object.entries(objectOf(entries) ?? {}).map(([name, value]) => [name, textOf(value)]);
}

const manifest = manifestAt(path.join(PACKAGE_ROOT, 'package.json'));

it('resolves a compiler shipped inside the package before an installed one', () => {
  const root = mkdtempSync(path.join(tmpdir(), 'shipped-compiler-'));
  temporaryRoots.push(root);
  const folder = path.join(root, 'compilers/typescript7');
  mkdirSync(folder, { recursive: true });
  writeFileSync(
    path.join(root, 'package.json'),
    JSON.stringify({ devDependencies: { '@typescript/native': 'npm:typescript@9.9.9' } }),
  );
  writeFileSync(path.join(folder, 'package.json'), '{"name":"typescript","version":"9.9.9"}');
  expect(shippedCompilerManifest('@typescript/native', root)).toBe(
    path.join(folder, 'package.json'),
  );
  expect(shippedCompilerManifest('typescript-js-api', root)).toBeUndefined();
  expect(resolveTool('@typescript/native', { packageRoot: root }).root).toBe(realpathSync(folder));
});

it('installs no second package that could take over the tsc command of a project', () => {
  const aliases = entriesOf(manifest, 'dependencies').filter(([, specifier]) =>
    specifier.startsWith('npm:typescript@'),
  );
  expect(aliases).toEqual([]);
});

it('depends on the platform binaries of the TypeScript 7 compiler it ships', () => {
  const compiler = manifestAt(path.join(resolveTool('@typescript/native').root, 'package.json'));
  const binaries = entriesOf(manifest, 'optionalDependencies');
  expect(Object.fromEntries(binaries)).toEqual(fieldOf(compiler, 'optionalDependencies'));
});
