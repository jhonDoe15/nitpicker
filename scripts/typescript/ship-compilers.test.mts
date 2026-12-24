import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, expect, it } from 'vitest';
import { cleanCompilers, compilersCommand, shipCompilers } from './ship-compilers.mjs';

const temporaryRoots: string[] = [];
afterEach(() => {
  for (const root of temporaryRoots.splice(0)) rmSync(root, { recursive: true, force: true });
});

function written(root: string, file: string, text: string): void {
  mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
  writeFileSync(path.join(root, file), text);
}

it('copies each listed compiler into its folder and takes the copies away again', () => {
  const root = mkdtempSync(path.join(tmpdir(), 'ship-compilers-'));
  temporaryRoots.push(root);
  written(root, 'package.json', '{"name":"host"}');
  written(
    root,
    'core/tooling/compilers/compiler-folders.json',
    '{"@typescript/native":"compilers/typescript7"}',
  );
  written(root, 'node_modules/@typescript/native/package.json', '{"name":"typescript"}');
  written(root, 'node_modules/@typescript/native/lib/version.cjs', '');
  written(root, 'node_modules/@typescript/native/node_modules/other/package.json', '{}');
  written(root, 'compilers/stale/package.json', '{}');
  shipCompilers(root);
  const shipped = path.join(root, 'compilers/typescript7');
  expect(existsSync(path.join(shipped, 'lib/version.cjs'))).toBe(true);
  expect(existsSync(path.join(shipped, 'node_modules'))).toBe(false);
  expect(existsSync(path.join(root, 'compilers/stale'))).toBe(false);
  cleanCompilers(root);
  expect(existsSync(path.join(root, 'compilers'))).toBe(false);
});

it('refuses to copy a compiler outside the shipped folder', () => {
  const root = mkdtempSync(path.join(tmpdir(), 'ship-compilers-'));
  temporaryRoots.push(root);
  written(root, 'package.json', '{"name":"host"}');
  written(root, 'node_modules/tool/package.json', '{"name":"tool"}');
  written(root, 'core/tooling/compilers/compiler-folders.json', '{"tool":"../escape"}');

  expect(() => {
    shipCompilers(root);
  }).toThrow('../escape is outside compilers');
});

it('ships or removes the compilers as the command line asks', () => {
  const root = mkdtempSync(path.join(tmpdir(), 'ship-compilers-'));
  temporaryRoots.push(root);
  written(root, 'package.json', '{"name":"host"}');
  written(root, 'core/tooling/compilers/compiler-folders.json', '{}');
  written(root, 'compilers/old', '');

  compilersCommand([], root);
  compilersCommand(['--clean'], root);

  expect(existsSync(path.join(root, 'compilers'))).toBe(false);
});
