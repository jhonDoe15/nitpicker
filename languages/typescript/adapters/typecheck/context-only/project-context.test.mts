import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import ts from 'typescript';
import { afterAll, describe, expect, it } from 'vitest';
import { contextOnlyFiles, contextOnlyOf, contextRoots } from './context-only-files.mts';
import { readLayout } from '../../../preset/head-policy.mts';

const roots: string[] = [];

afterAll(() => {
  for (const root of roots.splice(0)) rmSync(root, { recursive: true, force: true });
});

describe('context-only files under a symlinked project root', () => {
  it('reads the compiler real paths as files of the project', () => {
    const base = realpathSync(mkdtempSync(path.join(tmpdir(), 'context-only-link-')));
    const real = path.join(base, 'real');
    mkdirSync(real);
    const linked = path.join(base, 'linked');
    symlinkSync(real, linked, 'dir');
    try {
      const found = contextOnlyOf(linked, {
        complete: [path.join(real, 'src/a.ts'), path.join(real, 'web/b.ts')],
        scoped: [path.join(real, 'src/a.ts')],
      });
      expect([...found]).toStrictEqual(['web/b.ts']);
    } finally {
      rmSync(base, { recursive: true, force: true });
    }
  });
});

describe('context-only files of a config nitpicker cannot read', () => {
  it.each([
    ['is not JSON', '{ // a comment\n}'],
    ['is not an object', '[1]'],
    ['is null', 'null'],
  ])('finds none when the config %s', (_, text) => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'context-only-config-')));
    roots.push(root);
    const configPath = path.join(root, 'tsconfig.json');
    writeFileSync(configPath, text);

    expect(contextRoots(configPath, root, readLayout())).toBeUndefined();
    expect(contextOnlyFiles(configPath, root, { layout: readLayout(), ts })).toEqual(new Set());
  });
});

describe('context roots of a config that lists files outside the project or installed', () => {
  it('counts them as checked roots, whose diagnostics are never reported, so no scoped program is needed', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'context-only-installed-')));
    roots.push(root);
    const configPath = path.join(root, 'tsconfig.json');
    writeFileSync(
      configPath,
      JSON.stringify({
        files: ['node_modules/vitest/globals.d.ts', '../../node_modules/a/b.d.ts'],
      }),
    );

    expect(contextRoots(configPath, root, readLayout())).toBeUndefined();
  });

  it('keeps a project declaration file outside the layout as context', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'context-only-installed-')));
    roots.push(root);
    const configPath = path.join(root, 'tsconfig.json');
    writeFileSync(configPath, JSON.stringify({ files: ['types/env.d.ts'] }));

    expect(contextRoots(configPath, root, readLayout())).toEqual([]);
  });
});

describe('context-only files of a config with project references', () => {
  it('reads both programs with the referenced project', () => {
    const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'context-only-references-')));
    roots.push(root);
    mkdirSync(path.join(root, 'lib'));
    writeFileSync(path.join(root, 'lib/a.ts'), 'export const a = 1;\n');
    writeFileSync(path.join(root, 'lib/tsconfig.json'), '{"compilerOptions":{"composite":true}}');
    writeFileSync(path.join(root, 'env.d.ts'), 'declare const env: string;\n');
    const configPath = path.join(root, 'tsconfig.json');
    writeFileSync(
      configPath,
      JSON.stringify({ files: ['env.d.ts'], references: [{ path: './lib' }] }),
    );

    expect([...contextOnlyFiles(configPath, root, { layout: readLayout(), ts })]).toEqual([
      'env.d.ts',
    ]);
  });
});
